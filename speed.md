# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b104b7d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,963 | 15,796 | 0.8840× | 0.89× | ✅ |
| echo-1k | 17,029 | 18,762 | 0.9076× | 0.91× | ✅ |
| json | 22,289 | 23,703 | 0.9404× | 0.95× | ✅ |
| service-health | 16,567 | 18,353 | 0.9027× | 0.91× | ✅ |
| websocket | 6,905 | 8,495 | 0.8128× | 0.81× | ✅ |
| timer | 205,905 | 328,288 | 0.6272× | 0.63× | ✅ |
| app | 130,574 | 141,667 | 0.9217× | 0.92× | ✅ |
| http2 | 19,846 | 21,369 | 0.9287× | 0.92× | ✅ |
| table | 222,583 | 247,158 | 0.9006× | 0.91× | ✅ |
| channel | 92,164 | 101,630 | 0.9069× | 0.9× | ✅ |
| task | 33,068 | 33,571 | 0.9850× | 0.98× | ✅ |
| mysql | 50,818 | 52,381 | 0.9701× | 0.97× | ✅ |
| http-client | 35,521 | 37,709 | 0.9420× | 0.93× | ✅ |
| gzip | 194,531 | 197,661 | 0.9842× | 0.99× | ✅ |
| websocket-deflate | 180,085 | 181,773 | 0.9907× | 0.99× | ✅ |
| tcp-length | 4,820 | 4,945 | 0.9748× | 0.96× | ✅ |
| tcp-eof | 5,273 | 10,388 | 0.5076× | 0.5× | ✅ |
| udp | 7,739 | 8,136 | 0.9513× | 0.95× | ✅ |
| connect | 18,280 | 20,532 | 0.8903× | 0.89× | ✅ |
| https | 106,696 | 109,319 | 0.9760× | 0.98× | ✅ |
| wss | 101,899 | 105,216 | 0.9685× | 0.97× | ✅ |
| atomic | 51,078 | 51,709 | 0.9878× | 0.98× | ✅ |
| process-mode | 15,856 | 17,796 | 0.8910× | 0.89× | ✅ |
| http2-concurrent | 355,900 | 419,420 | 0.8486× | 0.85× | ✅ |
| websocket-64k | 90,196 | 159,938 | 0.5639× | 0.57× | ✅ |
| websocket-fragmented | 11,265 | 17,331 | 0.6500× | 0.7× | ✅ |
| upload | 417,140 | 1,260,677 | 0.3309× | 0.34× | ✅ |
| static | 33,191 | 64,754 | 0.5126× | 0.52× | ✅ |
| client | 18,944 | 20,469 | 0.9255× | 0.93× | ✅ |
| socket | 20,153 | 21,772 | 0.9256× | 0.93× | ✅ |
| pgsql | 23,248 | 25,380 | 0.9160× | 0.92× | ✅ |
| sqlite | 23,839 | 25,929 | 0.9194× | 0.92× | ✅ |
| curl | 84,368 | 87,830 | 0.9606× | 0.97× | ✅ |
| dns | 231,172 | 234,468 | 0.9859× | 0.99× | ✅ |
| file | 110,506 | 140,059 | 0.7890× | 0.79× | ✅ |

Geometric mean 0.8386×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
