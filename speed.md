# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7c16d27` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,012 | 15,744 | 0.8900× | 0.89× | ✅ |
| echo-1k | 17,064 | 18,706 | 0.9122× | 0.91× | ✅ |
| json | 22,257 | 23,579 | 0.9439× | 0.95× | ✅ |
| service-health | 16,637 | 18,351 | 0.9066× | 0.91× | ✅ |
| websocket | 6,998 | 8,486 | 0.8247× | 0.82× | ✅ |
| timer | 206,048 | 327,493 | 0.6292× | 0.63× | ✅ |
| app | 130,405 | 141,552 | 0.9212× | 0.92× | ✅ |
| http2 | 19,944 | 21,355 | 0.9339× | 0.92× | ✅ |
| table | 222,581 | 247,216 | 0.9003× | 0.91× | ✅ |
| channel | 92,222 | 101,622 | 0.9075× | 0.9× | ✅ |
| task | 33,085 | 33,520 | 0.9870× | 0.98× | ✅ |
| mysql | 50,848 | 52,289 | 0.9725× | 0.97× | ✅ |
| http-client | 35,593 | 37,712 | 0.9438× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,946 | 0.9740× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,745 | 8,136 | 0.9519× | 0.95× | ✅ |
| connect | 18,595 | 20,593 | 0.9030× | 0.89× | ✅ |
| https | 106,893 | 109,361 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,244 | 0.9704× | 0.97× | ✅ |
| atomic | 51,143 | 51,703 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,050 | 17,839 | 0.8997× | 0.89× | ✅ |
| http2-concurrent | 360,960 | 422,100 | 0.8552× | 0.85× | ✅ |
| websocket-64k | 84,957 | 160,007 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,407 | 17,416 | 0.6550× | 0.65× | ✅ |
| upload | 417,559 | 1,260,677 | 0.3312× | 0.34× | ✅ |
| static | 33,324 | 64,843 | 0.5139× | 0.52× | ✅ |
| client | 19,033 | 20,468 | 0.9299× | 0.93× | ✅ |
| socket | 20,251 | 21,785 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,283 | 25,378 | 0.9174× | 0.92× | ✅ |
| sqlite | 23,886 | 25,891 | 0.9226× | 0.92× | ✅ |
| curl | 84,403 | 88,032 | 0.9588× | 0.96× | ✅ |
| dns | 231,527 | 234,524 | 0.9872× | 0.99× | ✅ |
| file | 110,139 | 139,977 | 0.7868× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
