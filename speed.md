# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `840cc4d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,053 | 15,796 | 0.8897× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,757 | 0.9113× | 0.91× | ✅ |
| json | 22,287 | 23,633 | 0.9430× | 0.95× | ✅ |
| service-health | 16,644 | 18,355 | 0.9068× | 0.91× | ✅ |
| websocket | 7,029 | 8,505 | 0.8265× | 0.82× | ✅ |
| timer | 206,024 | 327,554 | 0.6290× | 0.63× | ✅ |
| app | 130,414 | 141,561 | 0.9213× | 0.92× | ✅ |
| http2 | 19,964 | 21,351 | 0.9350× | 0.92× | ✅ |
| table | 222,592 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,233 | 101,618 | 0.9076× | 0.9× | ✅ |
| task | 33,108 | 33,521 | 0.9877× | 0.98× | ✅ |
| mysql | 50,859 | 52,291 | 0.9726× | 0.97× | ✅ |
| http-client | 35,606 | 37,712 | 0.9442× | 0.93× | ✅ |
| gzip | 194,616 | 197,665 | 0.9846× | 0.99× | ✅ |
| websocket-deflate | 180,186 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,829 | 4,945 | 0.9766× | 0.96× | ✅ |
| tcp-eof | 5,196 | 10,388 | 0.5002× | 0.5× | ✅ |
| udp | 7,752 | 8,137 | 0.9528× | 0.95× | ✅ |
| connect | 18,569 | 20,524 | 0.9047× | 0.89× | ✅ |
| https | 106,884 | 109,314 | 0.9778× | 0.98× | ✅ |
| wss | 102,121 | 105,227 | 0.9705× | 0.97× | ✅ |
| atomic | 51,150 | 51,703 | 0.9893× | 0.98× | ✅ |
| process-mode | 16,035 | 17,790 | 0.9013× | 0.89× | ✅ |
| http2-concurrent | 359,279 | 419,442 | 0.8566× | 0.85× | ✅ |
| websocket-64k | 84,933 | 159,947 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,367 | 17,341 | 0.6555× | 0.65× | ✅ |
| upload | 417,546 | 1,260,596 | 0.3312× | 0.34× | ✅ |
| static | 33,291 | 64,811 | 0.5137× | 0.52× | ✅ |
| client | 19,043 | 20,468 | 0.9304× | 0.93× | ✅ |
| socket | 20,263 | 21,785 | 0.9301× | 0.93× | ✅ |
| pgsql | 23,297 | 25,375 | 0.9181× | 0.92× | ✅ |
| sqlite | 23,897 | 25,891 | 0.9230× | 0.92× | ✅ |
| curl | 84,413 | 87,851 | 0.9609× | 0.96× | ✅ |
| dns | 231,115 | 234,274 | 0.9865× | 0.99× | ✅ |
| file | 110,160 | 140,042 | 0.7866× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
