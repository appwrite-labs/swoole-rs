# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b254d66` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,004 | 15,741 | 0.8896× | 0.89× | ✅ |
| echo-1k | 17,071 | 18,711 | 0.9123× | 0.91× | ✅ |
| json | 22,329 | 23,652 | 0.9441× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 6,995 | 8,472 | 0.8257× | 0.82× | ✅ |
| timer | 206,037 | 328,299 | 0.6276× | 0.63× | ✅ |
| app | 130,614 | 141,704 | 0.9217× | 0.92× | ✅ |
| http2 | 19,944 | 21,365 | 0.9335× | 0.92× | ✅ |
| table | 224,627 | 247,602 | 0.9072× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,136 | 33,571 | 0.9870× | 0.98× | ✅ |
| mysql | 50,924 | 52,385 | 0.9721× | 0.97× | ✅ |
| http-client | 35,582 | 37,705 | 0.9437× | 0.93× | ✅ |
| gzip | 194,588 | 197,665 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9514× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,896 | 109,359 | 0.9775× | 0.98× | ✅ |
| wss | 102,129 | 105,229 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,047 | 17,838 | 0.8996× | 0.89× | ✅ |
| http2-concurrent | 360,637 | 422,459 | 0.8537× | 0.85× | ✅ |
| websocket-64k | 84,958 | 159,999 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,410 | 0.6554× | 0.65× | ✅ |
| upload | 417,662 | 1,260,746 | 0.3313× | 0.34× | ✅ |
| static | 33,335 | 64,845 | 0.5141× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,233 | 21,772 | 0.9293× | 0.93× | ✅ |
| pgsql | 23,317 | 25,378 | 0.9188× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,367 | 87,831 | 0.9606× | 0.96× | ✅ |
| dns | 231,565 | 234,681 | 0.9867× | 0.99× | ✅ |
| file | 110,157 | 139,966 | 0.7870× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
