# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b672d0f` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,796 | 0.8800× | 0.89× | ✅ |
| echo-1k | 16,961 | 18,757 | 0.9042× | 0.91× | ✅ |
| json | 22,149 | 23,633 | 0.9372× | 0.95× | ✅ |
| service-health | 16,500 | 18,355 | 0.8990× | 0.91× | ✅ |
| websocket | 7,001 | 8,497 | 0.8239× | 0.82× | ✅ |
| timer | 206,021 | 327,493 | 0.6291× | 0.63× | ✅ |
| app | 130,133 | 141,466 | 0.9199× | 0.92× | ✅ |
| http2 | 19,993 | 21,351 | 0.9364× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,618 | 0.9059× | 0.9× | ✅ |
| task | 32,932 | 33,515 | 0.9826× | 0.98× | ✅ |
| mysql | 50,716 | 52,293 | 0.9699× | 0.97× | ✅ |
| http-client | 35,547 | 37,704 | 0.9428× | 0.93× | ✅ |
| gzip | 194,692 | 197,661 | 0.9850× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9719× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,397 | 0.4971× | 0.5× | ✅ |
| udp | 7,734 | 8,136 | 0.9505× | 0.95× | ✅ |
| connect | 18,600 | 20,593 | 0.9032× | 0.89× | ✅ |
| https | 106,746 | 109,367 | 0.9760× | 0.98× | ✅ |
| wss | 102,117 | 105,243 | 0.9703× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,900 | 17,839 | 0.8913× | 0.89× | ✅ |
| http2-concurrent | 359,750 | 422,098 | 0.8523× | 0.85× | ✅ |
| websocket-64k | 84,929 | 160,003 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,408 | 0.6513× | 0.65× | ✅ |
| upload | 417,435 | 1,260,676 | 0.3311× | 0.34× | ✅ |
| static | 33,290 | 64,796 | 0.5138× | 0.52× | ✅ |
| client | 18,912 | 20,464 | 0.9242× | 0.93× | ✅ |
| socket | 20,112 | 21,775 | 0.9236× | 0.93× | ✅ |
| pgsql | 23,186 | 25,409 | 0.9125× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,308 | 88,056 | 0.9574× | 0.96× | ✅ |
| dns | 231,656 | 234,723 | 0.9869× | 0.99× | ✅ |
| file | 104,102 | 133,888 | 0.7775× | 0.79× | ✅ |

Geometric mean 0.8366×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
