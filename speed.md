# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `840cc4d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,030 | 15,741 | 0.8913× | 0.89× | ✅ |
| echo-1k | 17,075 | 18,703 | 0.9129× | 0.91× | ✅ |
| json | 22,268 | 23,579 | 0.9444× | 0.95× | ✅ |
| service-health | 16,648 | 18,351 | 0.9072× | 0.91× | ✅ |
| websocket | 7,010 | 8,486 | 0.8261× | 0.82× | ✅ |
| timer | 206,052 | 327,525 | 0.6291× | 0.63× | ✅ |
| app | 130,414 | 141,488 | 0.9217× | 0.92× | ✅ |
| http2 | 19,963 | 21,355 | 0.9348× | 0.92× | ✅ |
| table | 222,592 | 247,216 | 0.9004× | 0.91× | ✅ |
| channel | 92,233 | 101,622 | 0.9076× | 0.9× | ✅ |
| task | 33,108 | 33,521 | 0.9877× | 0.98× | ✅ |
| mysql | 50,859 | 52,291 | 0.9726× | 0.97× | ✅ |
| http-client | 35,606 | 37,713 | 0.9441× | 0.93× | ✅ |
| gzip | 194,613 | 197,661 | 0.9846× | 0.99× | ✅ |
| websocket-deflate | 180,182 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,829 | 4,945 | 0.9766× | 0.96× | ✅ |
| tcp-eof | 5,196 | 10,388 | 0.5002× | 0.5× | ✅ |
| udp | 7,752 | 8,137 | 0.9527× | 0.95× | ✅ |
| connect | 18,605 | 20,593 | 0.9035× | 0.89× | ✅ |
| https | 106,899 | 109,369 | 0.9774× | 0.98× | ✅ |
| wss | 102,144 | 105,253 | 0.9705× | 0.97× | ✅ |
| atomic | 51,154 | 51,703 | 0.9894× | 0.98× | ✅ |
| process-mode | 16,057 | 17,835 | 0.9003× | 0.89× | ✅ |
| http2-concurrent | 361,165 | 422,112 | 0.8556× | 0.85× | ✅ |
| websocket-64k | 84,969 | 160,011 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,423 | 17,416 | 0.6559× | 0.65× | ✅ |
| upload | 417,572 | 1,260,672 | 0.3312× | 0.34× | ✅ |
| static | 33,298 | 64,818 | 0.5137× | 0.52× | ✅ |
| client | 19,048 | 20,468 | 0.9306× | 0.93× | ✅ |
| socket | 20,262 | 21,782 | 0.9302× | 0.93× | ✅ |
| pgsql | 23,302 | 25,376 | 0.9183× | 0.92× | ✅ |
| sqlite | 23,905 | 25,891 | 0.9233× | 0.92× | ✅ |
| curl | 84,422 | 87,855 | 0.9609× | 0.96× | ✅ |
| dns | 231,381 | 235,131 | 0.9840× | 0.99× | ✅ |
| file | 110,154 | 140,041 | 0.7866× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
