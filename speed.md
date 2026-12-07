# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,026 | 15,796 | 0.8880× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,344 | 23,703 | 0.9427× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,498 | 0.8259× | 0.82× | ✅ |
| timer | 206,022 | 328,439 | 0.6273× | 0.63× | ✅ |
| app | 130,590 | 141,670 | 0.9218× | 0.92× | ✅ |
| http2 | 19,942 | 21,365 | 0.9334× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,139 | 33,570 | 0.9872× | 0.98× | ✅ |
| mysql | 50,912 | 52,381 | 0.9720× | 0.97× | ✅ |
| http-client | 35,578 | 37,709 | 0.9435× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9515× | 0.95× | ✅ |
| connect | 18,549 | 20,536 | 0.9033× | 0.89× | ✅ |
| https | 106,873 | 109,316 | 0.9777× | 0.98× | ✅ |
| wss | 102,106 | 105,220 | 0.9704× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,028 | 17,786 | 0.9011× | 0.89× | ✅ |
| http2-concurrent | 358,436 | 419,412 | 0.8546× | 0.85× | ✅ |
| websocket-64k | 84,923 | 159,942 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,355 | 17,334 | 0.6551× | 0.65× | ✅ |
| upload | 417,608 | 1,260,680 | 0.3313× | 0.34× | ✅ |
| static | 33,361 | 64,871 | 0.5143× | 0.52× | ✅ |
| client | 19,030 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,234 | 21,776 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,318 | 25,376 | 0.9189× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,368 | 88,013 | 0.9586× | 0.96× | ✅ |
| dns | 231,192 | 234,489 | 0.9859× | 0.99× | ✅ |
| file | 110,159 | 140,056 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
