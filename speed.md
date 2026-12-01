# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `75a3c81` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,009 | 15,792 | 0.8871× | 0.89× | ✅ |
| echo-1k | 17,071 | 18,758 | 0.9100× | 0.91× | ✅ |
| json | 22,334 | 23,699 | 0.9424× | 0.95× | ✅ |
| service-health | 16,613 | 18,349 | 0.9054× | 0.91× | ✅ |
| websocket | 6,965 | 8,498 | 0.8195× | 0.81× | ✅ |
| timer | 205,955 | 328,355 | 0.6272× | 0.63× | ✅ |
| app | 130,696 | 141,673 | 0.9225× | 0.92× | ✅ |
| http2 | 19,996 | 21,368 | 0.9358× | 0.92× | ✅ |
| table | 224,101 | 247,158 | 0.9067× | 0.91× | ✅ |
| channel | 92,206 | 101,630 | 0.9073× | 0.9× | ✅ |
| task | 33,105 | 33,567 | 0.9862× | 0.98× | ✅ |
| mysql | 50,909 | 52,381 | 0.9719× | 0.97× | ✅ |
| http-client | 35,560 | 37,710 | 0.9430× | 0.93× | ✅ |
| gzip | 194,582 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,150 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,826 | 4,945 | 0.9760× | 0.96× | ✅ |
| tcp-eof | 5,279 | 10,388 | 0.5082× | 0.5× | ✅ |
| udp | 7,743 | 8,136 | 0.9517× | 0.95× | ✅ |
| connect | 18,399 | 20,601 | 0.8931× | 0.89× | ✅ |
| https | 106,843 | 109,370 | 0.9769× | 0.98× | ✅ |
| wss | 102,057 | 105,243 | 0.9697× | 0.97× | ✅ |
| atomic | 51,127 | 51,709 | 0.9887× | 0.98× | ✅ |
| process-mode | 15,957 | 17,822 | 0.8953× | 0.89× | ✅ |
| http2-concurrent | 364,589 | 422,463 | 0.8630× | 0.85× | ✅ |
| websocket-64k | 90,285 | 160,000 | 0.5643× | 0.57× | ✅ |
| websocket-fragmented | 11,361 | 17,410 | 0.6525× | 0.65× | ✅ |
| upload | 417,629 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,276 | 64,816 | 0.5134× | 0.52× | ✅ |
| client | 19,013 | 20,465 | 0.9290× | 0.93× | ✅ |
| socket | 20,213 | 21,775 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,296 | 25,378 | 0.9180× | 0.92× | ✅ |
| sqlite | 23,893 | 25,929 | 0.9215× | 0.92× | ✅ |
| curl | 84,270 | 88,013 | 0.9575× | 0.96× | ✅ |
| dns | 231,362 | 234,623 | 0.9861× | 0.99× | ✅ |
| file | 110,583 | 140,059 | 0.7895× | 0.79× | ✅ |

Geometric mean 0.8407×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
