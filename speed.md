# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `855509e` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,745 | 0.8828× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,706 | 0.9069× | 0.91× | ✅ |
| json | 22,149 | 23,582 | 0.9392× | 0.95× | ✅ |
| service-health | 16,502 | 18,355 | 0.8991× | 0.91× | ✅ |
| websocket | 7,001 | 8,482 | 0.8254× | 0.82× | ✅ |
| timer | 205,962 | 327,466 | 0.6290× | 0.63× | ✅ |
| app | 130,190 | 141,452 | 0.9204× | 0.92× | ✅ |
| http2 | 19,994 | 21,350 | 0.9365× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,618 | 0.9059× | 0.9× | ✅ |
| task | 32,928 | 33,521 | 0.9823× | 0.98× | ✅ |
| mysql | 50,699 | 52,291 | 0.9695× | 0.97× | ✅ |
| http-client | 35,509 | 37,711 | 0.9416× | 0.93× | ✅ |
| gzip | 194,683 | 197,661 | 0.9849× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,726 | 8,137 | 0.9495× | 0.95× | ✅ |
| connect | 18,576 | 20,593 | 0.9021× | 0.89× | ✅ |
| https | 106,746 | 109,369 | 0.9760× | 0.98× | ✅ |
| wss | 102,117 | 105,244 | 0.9703× | 0.97× | ✅ |
| atomic | 51,017 | 51,700 | 0.9868× | 0.98× | ✅ |
| process-mode | 15,902 | 17,831 | 0.8918× | 0.89× | ✅ |
| http2-concurrent | 359,670 | 422,098 | 0.8521× | 0.85× | ✅ |
| websocket-64k | 84,932 | 160,011 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,336 | 17,419 | 0.6508× | 0.65× | ✅ |
| upload | 417,444 | 1,260,675 | 0.3311× | 0.34× | ✅ |
| static | 33,226 | 64,760 | 0.5131× | 0.52× | ✅ |
| client | 18,912 | 20,464 | 0.9242× | 0.93× | ✅ |
| socket | 20,118 | 21,786 | 0.9234× | 0.93× | ✅ |
| pgsql | 23,184 | 25,409 | 0.9124× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,313 | 87,875 | 0.9595× | 0.96× | ✅ |
| dns | 231,659 | 234,906 | 0.9862× | 0.99× | ✅ |
| file | 104,188 | 134,341 | 0.7756× | 0.79× | ✅ |

Geometric mean 0.8367×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
