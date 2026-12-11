// Swoole v6.3.1, src/protocol/http.cc (16a1cec6), unchanged.
/**
 * RFC 9110 8.6: 1*DIGIT surrounded by optional whitespace. Unlike strtoull(), signs, hex prefixes,
 * trailing garbage and overflow are rejected, so a front proxy and this server cannot frame the body differently.
 */
bool parse_decimal_u64(const char *p, const char *pe, uint64_t *out) {
    while (p < pe && (*p == ' ' || *p == '\t')) {
        p++;
    }
    const char *digits = p;
    uint64_t value = 0;
    while (p < pe && *p >= '0' && *p <= '9') {
        const unsigned digit = *p - '0';
        if (value > (UINT64_MAX - digit) / 10) {
            return false;
        }
        value = value * 10 + digit;
        p++;
    }
    if (p == digits) {
        return false;
    }
    while (p < pe && (*p == ' ' || *p == '\t')) {
        p++;
    }
    if (p != pe) {
        return false;
    }
    *out = value;
    return true;
}

/**
 * simple get headers info
 */
void Request::parse_header_info() {
    // header field start
    char *p = buffer_->str + request_line_length_ + (sizeof("\r\n") - 1);
    // point-end: start + strlen(all-header) without strlen("\r\n\r\n")
    char *pe = buffer_->str + header_length_ - (sizeof("\r\n\r\n") - 1);
    bool transfer_encoding = false;
    bool chunked_seen = false;
    bool after_chunked = false;

    for (; p < pe; p++) {
        if (*(p - 1) == '\n' && *(p - 2) == '\r') {
            if (SW_STR_ISTARTS_WITH(p, pe - p, "Content-Length:")) {
                // strlen("Content-Length:")
                p += (sizeof("Content-Length:") - 1);
                // Repeated identical values are allowed, conflicting ones are not.
                const char *line_end = static_cast<const char *>(memchr(p, '\r', pe - p));
                uint64_t value;
                if (!parse_decimal_u64(p, line_end ? line_end : pe, &value) ||
                    (known_length && content_length_ != value)) {
                    excepted = 1;
                    return;
                }
                content_length_ = value;
                known_length = 1;
            } else if (SW_STR_ISTARTS_WITH(p, pe - p, "Connection:")) {
                // strlen("Connection:")
                p += (sizeof("Connection:") - 1);
                // skip OWS
                while (*p == ' ' || *p == '\t') {
                    p++;
                }
                if (SW_STR_ISTARTS_WITH(p, pe - p, "keep-alive")) {
                    keep_alive = 1;
                }
            } else if (SW_STR_ISTARTS_WITH(p, pe - p, "Transfer-Encoding:")) {
                // strlen("Transfer-Encoding:")
                p += (sizeof("Transfer-Encoding:") - 1);
                char *value_end = (char *) memchr(p, '\r', pe - p + 1);
                transfer_encoding = true;
                while (true) {
                    while (p < value_end && (*p == ' ' || *p == '\t')) {
                        p++;
                    }
                    char *coding = p;
                    while (p < value_end && *p != ',') {
                        p++;
                    }
                    const size_t coding_length = rtrim_ows(coding, p - coding);
                    if (chunked_seen) {
                        after_chunked = true;
                    }
                    if (SW_STRCASEEQ(coding, coding_length, "chunked")) {
                        chunked_seen = true;
                    }
                    if (p == value_end) {
                        break;
                    }
                    p++;
                }
                p = value_end;
            } else if (SW_STR_ISTARTS_WITH(p, pe - p, "Content-Type:")) {
                delete form_data_;
                form_data_ = nullptr;
                p += (sizeof("Content-Type:") - 1);
                while (*p == ' ' || *p == '\t') {
                    p++;
                }
                if (SW_STR_ISTARTS_WITH(p, pe - p, "multipart/form-data")) {
                    form_data_ = new FormData();
                    form_data_->multipart_boundary_buf = p + (sizeof("multipart/form-data") - 1);
                    form_data_->multipart_boundary_len = rtrim_ows(
                        form_data_->multipart_boundary_buf, strchr(p, '\r') - form_data_->multipart_boundary_buf);
                }
            }
        }
    }

    if (transfer_encoding) {
        chunked = chunked_seen && !after_chunked;
        if (!chunked) {
            excepted = 1;
        }
    }
    header_parsed = 1;
}
