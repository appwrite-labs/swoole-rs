# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `302893e` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,038 | 15,792 | 0.8889× | 0.89× | ✅ |
| echo-1k | 17,098 | 18,757 | 0.9115× | 0.91× | ✅ |
| json | 22,282 | 23,633 | 0.9428× | 0.95× | ✅ |
| service-health | 16,640 | 18,351 | 0.9067× | 0.91× | ✅ |
| websocket | 7,005 | 8,506 | 0.8236× | 0.82× | ✅ |
| timer | 206,095 | 327,520 | 0.6293× | 0.63× | ✅ |
| app | 130,517 | 141,474 | 0.9226× | 0.92× | ✅ |
| http2 | 19,965 | 21,350 | 0.9351× | 0.92× | ✅ |
| table | 222,584 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,190 | 101,618 | 0.9072× | 0.9× | ✅ |
| task | 33,063 | 33,520 | 0.9864× | 0.98× | ✅ |
| mysql | 50,852 | 52,291 | 0.9725× | 0.97× | ✅ |
| http-client | 35,588 | 37,712 | 0.9437× | 0.93× | ✅ |
| gzip | 194,510 | 197,665 | 0.9840× | 0.99× | ✅ |
| websocket-deflate | 180,163 | 181,777 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,725 | 8,136 | 0.9495× | 0.95× | ✅ |
| connect | 18,597 | 20,528 | 0.9060× | 0.89× | ✅ |
| https | 106,880 | 109,319 | 0.9777× | 0.98× | ✅ |
| wss | 102,116 | 105,221 | 0.9705× | 0.97× | ✅ |
| atomic | 51,146 | 51,703 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,035 | 17,788 | 0.9015× | 0.89× | ✅ |
| http2-concurrent | 359,472 | 419,449 | 0.8570× | 0.85× | ✅ |
| websocket-64k | 84,927 | 159,946 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,335 | 17,337 | 0.6538× | 0.65× | ✅ |
| upload | 417,567 | 1,260,596 | 0.3312× | 0.34× | ✅ |
| static | 33,302 | 64,822 | 0.5137× | 0.52× | ✅ |
| client | 19,044 | 20,468 | 0.9304× | 0.93× | ✅ |
| socket | 20,243 | 21,785 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,318 | 25,412 | 0.9176× | 0.92× | ✅ |
| sqlite | 23,881 | 25,916 | 0.9215× | 0.92× | ✅ |
| curl | 84,475 | 87,863 | 0.9614× | 0.96× | ✅ |
| dns | 231,534 | 234,553 | 0.9871× | 0.99× | ✅ |
| file | 104,315 | 134,338 | 0.7765× | 0.79× | ✅ |

Geometric mean 0.8390×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
