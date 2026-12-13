param(
    [ValidateRange(1, 65535)][int]$DatabasePort = 55432,
    [ValidateRange(1, 65535)][int]$Port = 8787
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$composeFile = Join-Path $repoRoot 'compose.host-demo.yaml'
$environmentNames = @('MANBITNA_DEMO_DB_PORT', 'MANBITNA_PORT', 'MANBITNA_DEMO',
    'MANBITNA_FRESH_DATABASE', 'DATABASE_URL_OWNER', 'DATABASE_URL_APP')
$previous = @{}
foreach ($name in $environmentNames) { $previous[$name] = [Environment]::GetEnvironmentVariable($name, 'Process') }
$started = $false
$locationPushed = $false

try {
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        throw 'Rust/Cargo is required on the host. Install Rust, then rerun this script.'
    }
    if (-not (Get-Command docker -ErrorAction SilentlyContinue)) {
        throw 'Docker Desktop with Compose is required for the demo database.'
    }
    Push-Location $repoRoot
    $locationPushed = $true
    $env:MANBITNA_DEMO_DB_PORT = "$DatabasePort"
    $existing = docker compose -f $composeFile ps -q --all
    if ($LASTEXITCODE -ne 0) { throw 'Cannot access Docker Compose. Start Docker Desktop and try again.' }
    if ($existing) { throw 'The host demo database already exists. Stop the other launcher before starting another.' }

    $started = $true
    docker compose -f $composeFile up -d --wait --wait-timeout 90 db
    if ($LASTEXITCODE -ne 0) { throw 'The demo database did not start. Check Docker and the database port.' }

    $env:MANBITNA_PORT = "$Port"
    $env:MANBITNA_DEMO = '1'
    $env:MANBITNA_FRESH_DATABASE = '1'
    $env:DATABASE_URL_OWNER = "postgres://postgres@127.0.0.1:${DatabasePort}/postgres?sslmode=disable"
    Remove-Item Env:DATABASE_URL_APP -ErrorAction SilentlyContinue
    Write-Host "Building and starting the demo on the host. Open http://localhost:$Port when ready."
    Write-Host 'Press Ctrl+C to stop the demo and discard its database.'
    cargo run -p devserver --features demo
    if ($LASTEXITCODE -ne 0) { throw 'The host demo server failed; see the output above.' }
} finally {
    if ($started) { docker compose -f $composeFile down --remove-orphans }
    if ($locationPushed) { Pop-Location }
    foreach ($name in $environmentNames) { [Environment]::SetEnvironmentVariable($name, $previous[$name], 'Process') }
}
