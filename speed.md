# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7c16d27` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,031 | 15,796 | 0.8883× | 0.89× | ✅ |
| echo-1k | 17,083 | 18,757 | 0.9107× | 0.91× | ✅ |
| json | 22,280 | 23,634 | 0.9427× | 0.95× | ✅ |
| service-health | 16,633 | 18,355 | 0.9062× | 0.91× | ✅ |
| websocket | 7,017 | 8,505 | 0.8251× | 0.82× | ✅ |
| timer | 205,988 | 327,519 | 0.6289× | 0.63× | ✅ |
| app | 130,423 | 141,575 | 0.9212× | 0.92× | ✅ |
| http2 | 19,942 | 21,351 | 0.9340× | 0.92× | ✅ |
| table | 222,581 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,222 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,085 | 33,524 | 0.9869× | 0.98× | ✅ |
| mysql | 50,848 | 52,295 | 0.9723× | 0.97× | ✅ |
| http-client | 35,591 | 37,706 | 0.9439× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,745 | 8,136 | 0.9519× | 0.95× | ✅ |
| connect | 18,594 | 20,593 | 0.9029× | 0.89× | ✅ |
| https | 106,888 | 109,370 | 0.9773× | 0.98× | ✅ |
| wss | 102,133 | 105,253 | 0.9704× | 0.97× | ✅ |
| atomic | 51,143 | 51,700 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,050 | 17,832 | 0.9001× | 0.89× | ✅ |
| http2-concurrent | 360,990 | 422,098 | 0.8552× | 0.85× | ✅ |
| websocket-64k | 84,964 | 160,007 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,406 | 17,419 | 0.6548× | 0.65× | ✅ |
| upload | 417,573 | 1,260,676 | 0.3312× | 0.34× | ✅ |
| static | 33,382 | 64,901 | 0.5143× | 0.52× | ✅ |
| client | 19,036 | 20,464 | 0.9302× | 0.93× | ✅ |
| socket | 20,251 | 21,786 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,292 | 25,376 | 0.9179× | 0.92× | ✅ |
| sqlite | 23,894 | 25,891 | 0.9229× | 0.92× | ✅ |
| curl | 84,415 | 87,938 | 0.9599× | 0.96× | ✅ |
| dns | 231,511 | 234,298 | 0.9881× | 0.99× | ✅ |
| file | 110,136 | 140,038 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
