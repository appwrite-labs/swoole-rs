# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,023 | 15,796 | 0.8878× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,759 | 0.9112× | 0.91× | ✅ |
| json | 22,348 | 23,699 | 0.9430× | 0.95× | ✅ |
| service-health | 16,627 | 18,349 | 0.9061× | 0.91× | ✅ |
| websocket | 7,022 | 8,495 | 0.8266× | 0.82× | ✅ |
| timer | 206,012 | 328,317 | 0.6275× | 0.63× | ✅ |
| app | 130,652 | 141,747 | 0.9217× | 0.92× | ✅ |
| http2 | 19,943 | 21,365 | 0.9334× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,135 | 33,567 | 0.9871× | 0.98× | ✅ |
| mysql | 50,928 | 52,381 | 0.9723× | 0.97× | ✅ |
| http-client | 35,594 | 37,705 | 0.9440× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9515× | 0.95× | ✅ |
| connect | 18,587 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,901 | 109,362 | 0.9775× | 0.98× | ✅ |
| wss | 102,129 | 105,243 | 0.9704× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,047 | 17,832 | 0.8999× | 0.89× | ✅ |
| http2-concurrent | 360,853 | 422,457 | 0.8542× | 0.85× | ✅ |
| websocket-64k | 84,962 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,413 | 0.6552× | 0.65× | ✅ |
| upload | 417,648 | 1,260,753 | 0.3313× | 0.34× | ✅ |
| static | 33,306 | 64,816 | 0.5138× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,233 | 21,775 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,318 | 25,377 | 0.9189× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,659 | 88,011 | 0.9619× | 0.96× | ✅ |
| dns | 231,382 | 234,946 | 0.9848× | 0.99× | ✅ |
| file | 110,158 | 139,966 | 0.7870× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
