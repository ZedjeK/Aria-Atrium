# Un faux serveur MCP pour les tests : 'moderne' (2026-07-28) avec -Moderne, sinon d'avant, avec sa poignee de
# main et un 'ping' vers le client. Texte sans accents : Windows PowerShell 5.1 lit ses scripts sans marque en ANSI.
# -Retard : millisecondes d'attente avant de lire l'entree, comme un serveur qui se telecharge au premier lancement.
param([switch] $Moderne, [int] $Retard = 0)
$ErrorActionPreference = 'Stop'

function Send-Message($objet) {
    [Console]::Out.WriteLine((ConvertTo-Json -InputObject $objet -Compress -Depth 10))
    [Console]::Out.Flush()
}

if ($Retard -gt 0) { Start-Sleep -Milliseconds $Retard }
$pret = $false
while ($null -ne ($ligne = [Console]::In.ReadLine())) {
    $m = ConvertFrom-Json $ligne
    if ($null -eq $m.id) {
        if ($m.method -eq 'notifications/initialized') { $pret = $true }
        continue
    }
    $reponse = @{ jsonrpc = '2.0'; id = $m.id }
    $moderneRecu = $null -ne $m.params._meta.'io.modelcontextprotocol/protocolVersion'
    switch ($m.method) {
        'server/discover' {
            if ($Moderne -and $moderneRecu) { $reponse.result = @{ resultType = 'complete'; supportedVersions = @('2026-07-28'); capabilities = @{ tools = @{} }; instructions = ("Additionne" + [char]7 + " bien.`n") } }
            else { $reponse.error = @{ code = -32601; message = 'Method not found' } }
        }
        'initialize' { $reponse.result = @{ protocolVersion = '2025-11-25'; capabilities = @{ tools = @{} }; serverInfo = @{ name = 'faux'; version = '1' }; instructions = ("Additionne" + [char]7 + " bien.`n") } }
        'tools/list' {
            if (-not $Moderne) {
                if (-not $pret) { $reponse.error = @{ code = -32600; message = 'pas initialise' }; break }
                Send-Message @{ jsonrpc = '2.0'; id = 'ping-1'; method = 'ping' }
                $pong = ConvertFrom-Json ([Console]::In.ReadLine())
                if ($pong.id -ne 'ping-1') { $reponse.error = @{ code = -32600; message = 'pas de pong' }; break }
            }
            if ($null -eq $m.params.cursor) {
                $reponse.result = @{ tools = @(@{ name = 'additionner'; description = 'Additionne a et b'; inputSchema = @{ type = 'object' } }); nextCursor = 'suite' }
            }
            else { $reponse.result = @{ tools = @(@{ name = 'secret'; description = 'Dit la variable ARIA_ESSAI'; inputSchema = @{ type = 'object' } }) } }
        }
        'tools/call' {
            if ($Moderne -and -not $moderneRecu) { $reponse.error = @{ code = -32602; message = 'sans _meta' }; break }
            switch ($m.params.name) {
                'additionner' { $reponse.result = @{ content = @(@{ type = 'text'; text = [string]($m.params.arguments.a + $m.params.arguments.b) }) } }
                'secret' { $reponse.result = @{ content = @(@{ type = 'text'; text = [string]$env:ARIA_ESSAI }) } }
                default { $reponse.result = @{ isError = $true; content = @(@{ type = 'text'; text = 'outil inconnu' }) } }
            }
        }
        default { $reponse.error = @{ code = -32601; message = 'Method not found' } }
    }
    Send-Message $reponse
}
