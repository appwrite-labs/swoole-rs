# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,004 | 15,741 | 0.8897× | 0.89× | ✅ |
| echo-1k | 17,071 | 18,707 | 0.9125× | 0.91× | ✅ |
| json | 22,332 | 23,648 | 0.9444× | 0.95× | ✅ |
| service-health | 16,627 | 18,349 | 0.9061× | 0.91× | ✅ |
| websocket | 6,999 | 8,479 | 0.8255× | 0.82× | ✅ |
| timer | 206,056 | 328,364 | 0.6275× | 0.63× | ✅ |
| app | 130,610 | 141,764 | 0.9213× | 0.92× | ✅ |
| http2 | 19,939 | 21,369 | 0.9331× | 0.92× | ✅ |
| table | 224,627 | 247,606 | 0.9072× | 0.91× | ✅ |
| channel | 92,223 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,136 | 33,574 | 0.9870× | 0.98× | ✅ |
| mysql | 50,909 | 52,385 | 0.9718× | 0.97× | ✅ |
| http-client | 35,590 | 37,708 | 0.9438× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9741× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9515× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,896 | 109,359 | 0.9775× | 0.98× | ✅ |
| wss | 102,129 | 105,243 | 0.9704× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,050 | 17,831 | 0.9001× | 0.89× | ✅ |
| http2-concurrent | 360,717 | 422,450 | 0.8539× | 0.85× | ✅ |
| websocket-64k | 84,959 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,413 | 0.6552× | 0.65× | ✅ |
| upload | 417,648 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,324 | 64,834 | 0.5140× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9296× | 0.93× | ✅ |
| socket | 20,234 | 21,775 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,322 | 25,377 | 0.9190× | 0.92× | ✅ |
| sqlite | 23,895 | 25,929 | 0.9216× | 0.92× | ✅ |
| curl | 84,445 | 87,834 | 0.9614× | 0.96× | ✅ |
| dns | 231,047 | 234,709 | 0.9844× | 0.99× | ✅ |
| file | 110,197 | 140,059 | 0.7868× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
