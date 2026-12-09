# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7c16d27` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,035 | 15,796 | 0.8885× | 0.89× | ✅ |
| echo-1k | 17,087 | 18,757 | 0.9109× | 0.91× | ✅ |
| json | 22,280 | 23,633 | 0.9427× | 0.95× | ✅ |
| service-health | 16,633 | 18,355 | 0.9062× | 0.91× | ✅ |
| websocket | 7,017 | 8,502 | 0.8253× | 0.82× | ✅ |
| timer | 206,002 | 327,570 | 0.6289× | 0.63× | ✅ |
| app | 130,396 | 141,531 | 0.9213× | 0.92× | ✅ |
| http2 | 19,945 | 21,351 | 0.9342× | 0.92× | ✅ |
| table | 222,581 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,222 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,089 | 33,517 | 0.9872× | 0.98× | ✅ |
| mysql | 50,848 | 52,295 | 0.9723× | 0.97× | ✅ |
| http-client | 35,596 | 37,706 | 0.9441× | 0.93× | ✅ |
| gzip | 194,602 | 197,665 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,745 | 8,136 | 0.9519× | 0.95× | ✅ |
| connect | 18,594 | 20,593 | 0.9029× | 0.89× | ✅ |
| https | 106,888 | 109,361 | 0.9774× | 0.98× | ✅ |
| wss | 102,129 | 105,240 | 0.9704× | 0.97× | ✅ |
| atomic | 51,143 | 51,703 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,047 | 17,832 | 0.8999× | 0.89× | ✅ |
| http2-concurrent | 361,085 | 422,112 | 0.8554× | 0.85× | ✅ |
| websocket-64k | 84,957 | 160,011 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,419 | 0.6550× | 0.65× | ✅ |
| upload | 417,563 | 1,260,676 | 0.3312× | 0.34× | ✅ |
| static | 33,411 | 64,930 | 0.5146× | 0.52× | ✅ |
| client | 19,037 | 20,468 | 0.9301× | 0.93× | ✅ |
| socket | 20,251 | 21,785 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,293 | 25,376 | 0.9179× | 0.92× | ✅ |
| sqlite | 23,894 | 25,891 | 0.9229× | 0.92× | ✅ |
| curl | 84,411 | 88,029 | 0.9589× | 0.96× | ✅ |
| dns | 231,115 | 234,731 | 0.9846× | 0.99× | ✅ |
| file | 110,141 | 139,668 | 0.7886× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
