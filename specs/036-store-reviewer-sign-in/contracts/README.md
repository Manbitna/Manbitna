# Contracts: Store reviewer sign-in

No contract change. The app's sign-in code request and verification keep their request and response
shapes (202 with `resend_after_seconds`; same problems). The reviewer email gets the same answer as any
other address, so the response never reveals that the exception is on.
