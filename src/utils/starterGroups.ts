/** Localize only unchanged app-provided folder names; never translate arbitrary user names. */
export function localizeStarterGroup<T extends { id: string; name: string }>(group: T, t: (text: string) => string): T {
  const defaults: [string, string, string, string][] = [
    ['group-prod', 'Produkcja (Linux/SSH)', 'Production (Linux/SSH)', t('Produkcja (Linux/SSH)')],
    ['group-rdp', 'Serwery Windows (RDP)', 'Windows Servers (RDP)', t('Serwery Windows (RDP)')],
    ['group-tunnels', 'Tunele & Bastion', 'Tunnels & Bastion', t('Tunele & Bastion')],
    ['group-tunnels', 'Tunele & SOCKS5 Proxy', 'Tunnels & SOCKS5 Proxy', t('Tunele & SOCKS5 Proxy')],
  ];
  const match = defaults.find(([id, pl, en]) => group.id === id && (group.name === pl || group.name === en));
  return match && match[3] !== group.name ? { ...group, name: match[3] } : group;
}
