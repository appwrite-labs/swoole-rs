# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `245cf64` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,031 | 15,796 | 0.8883× | 0.89× | ✅ |
| echo-1k | 17,083 | 18,757 | 0.9107× | 0.91× | ✅ |
| json | 22,276 | 23,633 | 0.9426× | 0.95× | ✅ |
| service-health | 16,633 | 18,355 | 0.9062× | 0.91× | ✅ |
| websocket | 7,017 | 8,502 | 0.8254× | 0.82× | ✅ |
| timer | 206,075 | 327,566 | 0.6291× | 0.63× | ✅ |
| app | 130,438 | 141,470 | 0.9220× | 0.92× | ✅ |
| http2 | 19,943 | 21,351 | 0.9341× | 0.92× | ✅ |
| table | 222,581 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,222 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,089 | 33,520 | 0.9871× | 0.98× | ✅ |
| mysql | 50,843 | 52,295 | 0.9722× | 0.97× | ✅ |
| http-client | 35,595 | 37,706 | 0.9440× | 0.93× | ✅ |
| gzip | 194,602 | 197,665 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,746 | 8,136 | 0.9520× | 0.95× | ✅ |
| connect | 18,594 | 20,593 | 0.9029× | 0.89× | ✅ |
| https | 106,887 | 109,361 | 0.9774× | 0.98× | ✅ |
| wss | 102,129 | 105,250 | 0.9704× | 0.97× | ✅ |
| atomic | 51,139 | 51,703 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,050 | 17,842 | 0.8996× | 0.89× | ✅ |
| http2-concurrent | 361,137 | 422,101 | 0.8556× | 0.85× | ✅ |
| websocket-64k | 84,962 | 160,007 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,407 | 17,419 | 0.6548× | 0.65× | ✅ |
| upload | 417,574 | 1,260,675 | 0.3312× | 0.34× | ✅ |
| static | 33,306 | 64,825 | 0.5138× | 0.52× | ✅ |
| client | 19,033 | 20,468 | 0.9299× | 0.93× | ✅ |
| socket | 20,251 | 21,786 | 0.9295× | 0.93× | ✅ |
| pgsql | 23,283 | 25,376 | 0.9175× | 0.92× | ✅ |
| sqlite | 23,886 | 25,891 | 0.9226× | 0.92× | ✅ |
| curl | 84,404 | 87,955 | 0.9596× | 0.96× | ✅ |
| dns | 231,629 | 234,752 | 0.9867× | 0.99× | ✅ |
| file | 110,133 | 140,038 | 0.7864× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
