# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,023 | 15,796 | 0.8878× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,344 | 23,703 | 0.9427× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,022 | 8,498 | 0.8263× | 0.82× | ✅ |
| timer | 206,013 | 328,256 | 0.6276× | 0.63× | ✅ |
| app | 130,599 | 141,645 | 0.9220× | 0.92× | ✅ |
| http2 | 19,944 | 21,366 | 0.9335× | 0.92× | ✅ |
| table | 224,179 | 247,158 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,631 | 0.9074× | 0.9× | ✅ |
| task | 33,139 | 33,571 | 0.9872× | 0.98× | ✅ |
| mysql | 50,928 | 52,381 | 0.9723× | 0.97× | ✅ |
| http-client | 35,581 | 37,707 | 0.9436× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9515× | 0.95× | ✅ |
| connect | 18,586 | 20,597 | 0.9024× | 0.89× | ✅ |
| https | 106,910 | 109,367 | 0.9775× | 0.98× | ✅ |
| wss | 102,133 | 105,233 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,051 | 17,842 | 0.8996× | 0.89× | ✅ |
| http2-concurrent | 360,635 | 422,457 | 0.8537× | 0.85× | ✅ |
| websocket-64k | 84,964 | 159,999 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,406 | 17,410 | 0.6552× | 0.65× | ✅ |
| upload | 417,648 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,335 | 64,845 | 0.5141× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,233 | 21,775 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,322 | 25,376 | 0.9190× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,366 | 87,880 | 0.9600× | 0.96× | ✅ |
| dns | 231,529 | 234,470 | 0.9875× | 0.99× | ✅ |
| file | 110,179 | 140,055 | 0.7867× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
