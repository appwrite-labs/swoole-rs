# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `404522f` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,936 | 15,741 | 0.8853× | 0.91× | ✅ |
| echo-1k | 17,006 | 18,707 | 0.9090× | 0.92× | ✅ |
| json | 22,265 | 23,652 | 0.9414× | 0.95× | ✅ |
| service-health | 16,558 | 18,349 | 0.9024× | 0.92× | ✅ |
| websocket | 6,882 | 8,479 | 0.8117× | 0.81× | ✅ |
| timer | 206,043 | 328,253 | 0.6277× | 0.65× | ✅ |
| app | 130,298 | 141,738 | 0.9193× | 0.93× | ✅ |
| http2 | 19,860 | 21,364 | 0.9296× | 0.92× | ✅ |
| table | 223,598 | 247,602 | 0.9031× | 0.96× | ✅ |
| channel | 92,088 | 101,626 | 0.9061× | 0.9× | ✅ |
| task | 32,987 | 33,570 | 0.9826× | 0.98× | ✅ |
| mysql | 50,808 | 52,385 | 0.9699× | 0.97× | ✅ |
| http-client | 35,478 | 37,709 | 0.9408× | 0.93× | ✅ |
| gzip | 194,537 | 197,665 | 0.9842× | 0.99× | ✅ |
| websocket-deflate | 180,069 | 181,773 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,815 | 4,945 | 0.9738× | 0.96× | ✅ |
| tcp-eof | 5,264 | 10,385 | 0.5069× | 0.5× | ✅ |
| udp | 7,739 | 8,136 | 0.9512× | 0.95× | ✅ |
| connect | 18,271 | 20,536 | 0.8897× | 0.93× | ✅ |
| https | 106,623 | 109,308 | 0.9754× | 0.98× | ✅ |
| wss | 101,823 | 105,220 | 0.9677× | 0.97× | ✅ |
| atomic | 51,072 | 51,709 | 0.9877× | 0.98× | ✅ |
| process-mode | 15,881 | 17,777 | 0.8933× | 0.89× | ✅ |
| http2-concurrent | 356,278 | 419,420 | 0.8495× | 0.89× | ✅ |
| websocket-64k | 90,197 | 159,938 | 0.5639× | 0.57× | ✅ |
| websocket-fragmented | 12,117 | 17,331 | 0.6992× | 0.72× | ✅ |
| upload | 417,138 | 1,260,680 | 0.3309× | 0.35× | ✅ |
| static | 33,123 | 64,772 | 0.5114× | 0.62× | ✅ |
| client | 18,935 | 20,469 | 0.9250× | 0.93× | ✅ |
| socket | 20,145 | 21,772 | 0.9253× | 0.93× | ✅ |
| pgsql | 23,250 | 25,378 | 0.9162× | 0.92× | ✅ |
| sqlite | 23,815 | 25,929 | 0.9185× | 0.93× | ✅ |
| curl | 84,373 | 88,012 | 0.9587× | 1.03× | ✅ |
| dns | 231,336 | 234,291 | 0.9874× | 0.99× | ✅ |
| file | 109,671 | 140,059 | 0.7830× | 0.83× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
