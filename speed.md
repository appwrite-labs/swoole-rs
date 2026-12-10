# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `805623a` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,796 | 0.8800× | 0.89× | ✅ |
| echo-1k | 16,961 | 18,757 | 0.9042× | 0.91× | ✅ |
| json | 22,144 | 23,633 | 0.9370× | 0.95× | ✅ |
| service-health | 16,502 | 18,355 | 0.8991× | 0.91× | ✅ |
| websocket | 7,001 | 8,502 | 0.8235× | 0.82× | ✅ |
| timer | 205,912 | 327,531 | 0.6287× | 0.63× | ✅ |
| app | 130,100 | 141,535 | 0.9192× | 0.92× | ✅ |
| http2 | 19,993 | 21,351 | 0.9364× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,618 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,524 | 0.9822× | 0.98× | ✅ |
| mysql | 50,720 | 52,291 | 0.9700× | 0.97× | ✅ |
| http-client | 35,513 | 37,712 | 0.9417× | 0.93× | ✅ |
| gzip | 194,709 | 197,665 | 0.9850× | 0.99× | ✅ |
| websocket-deflate | 180,134 | 181,773 | 0.9910× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,725 | 8,137 | 0.9495× | 0.95× | ✅ |
| connect | 18,576 | 20,593 | 0.9021× | 0.89× | ✅ |
| https | 106,751 | 109,369 | 0.9761× | 0.98× | ✅ |
| wss | 102,117 | 105,253 | 0.9702× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,900 | 17,838 | 0.8913× | 0.89× | ✅ |
| http2-concurrent | 359,900 | 422,109 | 0.8526× | 0.85× | ✅ |
| websocket-64k | 84,933 | 160,011 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,419 | 0.6509× | 0.65× | ✅ |
| upload | 417,443 | 1,260,681 | 0.3311× | 0.34× | ✅ |
| static | 33,226 | 64,760 | 0.5131× | 0.52× | ✅ |
| client | 18,908 | 20,468 | 0.9238× | 0.93× | ✅ |
| socket | 20,118 | 21,785 | 0.9235× | 0.93× | ✅ |
| pgsql | 23,183 | 25,413 | 0.9122× | 0.92× | ✅ |
| sqlite | 23,747 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,308 | 87,879 | 0.9594× | 0.96× | ✅ |
| dns | 231,272 | 234,536 | 0.9861× | 0.99× | ✅ |
| file | 104,177 | 134,341 | 0.7755× | 0.79× | ✅ |

Geometric mean 0.8364×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
