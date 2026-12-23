# Contract changes

These operations now answer `200 application/pdf` instead of `text/html`, with the same parameters:
`printStaffDirectory`, `printStudentDirectory`, and the progress report print (029). The directory
operations drop `cursor`. All may answer `429` with problem code `rate_limited` when the renderer is
busy. The owning contracts (018, 029) are edited in place so the clients regenerate from one source.
