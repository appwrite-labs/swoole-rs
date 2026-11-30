# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `1013ae9` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,964 | 15,792 | 0.8842× | 0.89× | ✅ |
| echo-1k | 17,029 | 18,762 | 0.9076× | 0.91× | ✅ |
| json | 22,293 | 23,703 | 0.9405× | 0.95× | ✅ |
| service-health | 16,578 | 18,349 | 0.9035× | 0.91× | ✅ |
| websocket | 6,909 | 8,502 | 0.8126× | 0.81× | ✅ |
| timer | 205,909 | 328,384 | 0.6270× | 0.63× | ✅ |
| app | 130,549 | 141,679 | 0.9214× | 0.92× | ✅ |
| http2 | 19,865 | 21,365 | 0.9298× | 0.92× | ✅ |
| table | 222,594 | 247,154 | 0.9006× | 0.91× | ✅ |
| channel | 92,171 | 101,626 | 0.9070× | 0.9× | ✅ |
| task | 33,068 | 33,574 | 0.9849× | 0.98× | ✅ |
| mysql | 50,808 | 52,385 | 0.9699× | 0.97× | ✅ |
| http-client | 35,513 | 37,705 | 0.9419× | 0.93× | ✅ |
| gzip | 194,535 | 197,661 | 0.9842× | 0.99× | ✅ |
| websocket-deflate | 180,106 | 181,777 | 0.9908× | 0.99× | ✅ |
| tcp-length | 4,824 | 4,948 | 0.9750× | 0.96× | ✅ |
| tcp-eof | 5,275 | 10,388 | 0.5078× | 0.5× | ✅ |
| udp | 7,739 | 8,136 | 0.9512× | 0.95× | ✅ |
| connect | 18,274 | 20,536 | 0.8899× | 0.89× | ✅ |
| https | 106,703 | 109,316 | 0.9761× | 0.98× | ✅ |
| wss | 101,908 | 105,220 | 0.9685× | 0.97× | ✅ |
| atomic | 51,077 | 51,706 | 0.9878× | 0.98× | ✅ |
| process-mode | 15,855 | 17,793 | 0.8911× | 0.89× | ✅ |
| http2-concurrent | 356,140 | 419,412 | 0.8491× | 0.85× | ✅ |
| websocket-64k | 90,209 | 159,942 | 0.5640× | 0.57× | ✅ |
| websocket-fragmented | 12,121 | 17,334 | 0.6992× | 0.7× | ✅ |
| upload | 417,125 | 1,260,680 | 0.3309× | 0.34× | ✅ |
| static | 33,205 | 64,776 | 0.5126× | 0.52× | ✅ |
| client | 18,936 | 20,469 | 0.9251× | 0.93× | ✅ |
| socket | 20,150 | 21,775 | 0.9254× | 0.93× | ✅ |
| pgsql | 23,250 | 25,380 | 0.9161× | 0.92× | ✅ |
| sqlite | 23,831 | 25,929 | 0.9191× | 0.92× | ✅ |
| curl | 84,375 | 87,833 | 0.9606× | 0.97× | ✅ |
| dns | 231,155 | 234,358 | 0.9863× | 0.99× | ✅ |
| file | 110,332 | 140,059 | 0.7878× | 0.79× | ✅ |

Geometric mean 0.8404×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
