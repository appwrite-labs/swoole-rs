# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,003 | 15,745 | 0.8894× | 0.89× | ✅ |
| echo-1k | 17,067 | 18,711 | 0.9121× | 0.91× | ✅ |
| json | 22,329 | 23,652 | 0.9441× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 6,995 | 8,472 | 0.8256× | 0.82× | ✅ |
| timer | 206,059 | 328,231 | 0.6278× | 0.63× | ✅ |
| app | 130,596 | 141,755 | 0.9213× | 0.92× | ✅ |
| http2 | 19,943 | 21,364 | 0.9335× | 0.92× | ✅ |
| table | 224,627 | 247,606 | 0.9072× | 0.91× | ✅ |
| channel | 92,223 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,136 | 33,567 | 0.9872× | 0.98× | ✅ |
| mysql | 50,924 | 52,385 | 0.9721× | 0.97× | ✅ |
| http-client | 35,579 | 37,709 | 0.9435× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,385 | 0.5093× | 0.5× | ✅ |
| udp | 7,742 | 8,136 | 0.9515× | 0.95× | ✅ |
| connect | 18,583 | 20,601 | 0.9020× | 0.89× | ✅ |
| https | 106,901 | 109,367 | 0.9775× | 0.98× | ✅ |
| wss | 102,133 | 105,229 | 0.9706× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,047 | 17,823 | 0.9004× | 0.89× | ✅ |
| http2-concurrent | 360,722 | 422,451 | 0.8539× | 0.85× | ✅ |
| websocket-64k | 84,962 | 159,999 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,407 | 17,413 | 0.6551× | 0.65× | ✅ |
| upload | 417,645 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,335 | 64,845 | 0.5141× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,234 | 21,776 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,327 | 25,376 | 0.9193× | 0.92× | ✅ |
| sqlite | 23,895 | 25,929 | 0.9216× | 0.92× | ✅ |
| curl | 84,372 | 88,009 | 0.9587× | 0.96× | ✅ |
| dns | 231,261 | 234,698 | 0.9854× | 0.99× | ✅ |
| file | 110,168 | 139,970 | 0.7871× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
