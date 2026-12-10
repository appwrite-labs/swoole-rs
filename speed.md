# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `5080d66` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,796 | 0.8800× | 0.89× | ✅ |
| echo-1k | 16,961 | 18,757 | 0.9042× | 0.91× | ✅ |
| json | 22,149 | 23,633 | 0.9372× | 0.95× | ✅ |
| service-health | 16,502 | 18,355 | 0.8991× | 0.91× | ✅ |
| websocket | 7,001 | 8,502 | 0.8235× | 0.82× | ✅ |
| timer | 205,935 | 327,518 | 0.6288× | 0.63× | ✅ |
| app | 130,097 | 141,540 | 0.9192× | 0.92× | ✅ |
| http2 | 19,991 | 21,354 | 0.9361× | 0.92× | ✅ |
| table | 222,452 | 247,216 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,622 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,520 | 0.9823× | 0.98× | ✅ |
| mysql | 50,716 | 52,295 | 0.9698× | 0.97× | ✅ |
| http-client | 35,513 | 37,708 | 0.9418× | 0.93× | ✅ |
| gzip | 194,700 | 197,665 | 0.9850× | 0.99× | ✅ |
| websocket-deflate | 180,134 | 181,773 | 0.9910× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,385 | 0.4977× | 0.5× | ✅ |
| udp | 7,725 | 8,136 | 0.9496× | 0.95× | ✅ |
| connect | 18,576 | 20,528 | 0.9049× | 0.89× | ✅ |
| https | 106,751 | 109,319 | 0.9765× | 0.98× | ✅ |
| wss | 102,117 | 105,227 | 0.9704× | 0.97× | ✅ |
| atomic | 51,012 | 51,703 | 0.9866× | 0.98× | ✅ |
| process-mode | 15,902 | 17,785 | 0.8941× | 0.89× | ✅ |
| http2-concurrent | 359,875 | 419,457 | 0.8580× | 0.85× | ✅ |
| websocket-64k | 84,928 | 159,950 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,337 | 0.6540× | 0.65× | ✅ |
| upload | 417,444 | 1,260,594 | 0.3311× | 0.34× | ✅ |
| static | 33,233 | 64,753 | 0.5132× | 0.52× | ✅ |
| client | 18,913 | 20,465 | 0.9241× | 0.93× | ✅ |
| socket | 20,112 | 21,785 | 0.9232× | 0.93× | ✅ |
| pgsql | 23,178 | 25,418 | 0.9119× | 0.92× | ✅ |
| sqlite | 23,744 | 25,901 | 0.9167× | 0.92× | ✅ |
| curl | 84,312 | 88,052 | 0.9575× | 0.96× | ✅ |
| dns | 231,146 | 234,492 | 0.9857× | 0.99× | ✅ |
| file | 104,162 | 134,338 | 0.7754× | 0.79× | ✅ |

Geometric mean 0.8368×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
