# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `302893e` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,034 | 15,796 | 0.8885× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,757 | 0.9113× | 0.91× | ✅ |
| json | 22,282 | 23,633 | 0.9428× | 0.95× | ✅ |
| service-health | 16,636 | 18,355 | 0.9064× | 0.91× | ✅ |
| websocket | 7,001 | 8,505 | 0.8232× | 0.82× | ✅ |
| timer | 206,056 | 327,474 | 0.6292× | 0.63× | ✅ |
| app | 130,515 | 141,550 | 0.9220× | 0.92× | ✅ |
| http2 | 19,961 | 21,350 | 0.9349× | 0.92× | ✅ |
| table | 222,584 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,190 | 101,618 | 0.9072× | 0.9× | ✅ |
| task | 33,060 | 33,520 | 0.9863× | 0.98× | ✅ |
| mysql | 50,855 | 52,295 | 0.9725× | 0.97× | ✅ |
| http-client | 35,588 | 37,712 | 0.9437× | 0.93× | ✅ |
| gzip | 194,507 | 197,665 | 0.9840× | 0.99× | ✅ |
| websocket-deflate | 180,163 | 181,777 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,725 | 8,136 | 0.9495× | 0.95× | ✅ |
| connect | 18,598 | 20,589 | 0.9033× | 0.89× | ✅ |
| https | 106,883 | 109,369 | 0.9773× | 0.98× | ✅ |
| wss | 102,116 | 105,250 | 0.9702× | 0.97× | ✅ |
| atomic | 51,146 | 51,703 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,039 | 17,838 | 0.8991× | 0.89× | ✅ |
| http2-concurrent | 359,271 | 422,099 | 0.8512× | 0.85× | ✅ |
| websocket-64k | 84,931 | 160,011 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,335 | 17,419 | 0.6507× | 0.65× | ✅ |
| upload | 417,563 | 1,260,675 | 0.3312× | 0.34× | ✅ |
| static | 33,309 | 64,843 | 0.5137× | 0.52× | ✅ |
| client | 19,040 | 20,468 | 0.9302× | 0.93× | ✅ |
| socket | 20,249 | 21,785 | 0.9295× | 0.93× | ✅ |
| pgsql | 23,311 | 25,408 | 0.9174× | 0.92× | ✅ |
| sqlite | 23,881 | 25,916 | 0.9215× | 0.92× | ✅ |
| curl | 84,474 | 88,056 | 0.9593× | 0.96× | ✅ |
| dns | 231,153 | 234,460 | 0.9859× | 0.99× | ✅ |
| file | 104,314 | 134,338 | 0.7765× | 0.79× | ✅ |

Geometric mean 0.8384×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
