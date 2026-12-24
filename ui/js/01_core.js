  const THEMES = [
    { id: 'emerald',  name: 'Emerald', bg: '#15171c', card: '#242830', accent: '#1bd96a' },
    { id: 'glass',    name: 'Liquid Glass',       bg: '#070c17', card: 'rgba(18,30,54,0.46)', accent: '#38bdf8', isGlass: true },
    { id: 'amoled',   name: 'AMOLED Black',       bg: '#050608', card: '#14161c', accent: '#1bd96a' },
    { id: 'obsidian', name: 'Obsidian Purple',    bg: '#141120', card: '#241f35', accent: '#a855f7' },
  ];

  const ICONS = {
    grass:   `<svg class="gp-ico" viewBox="0 0 48 48" fill="none"><polygon points="24,44 43,35 37,32 24,38 11,33" fill="rgba(0,0,0,0.28)"/><polygon points="8,14 24,22 24,41 8,33" fill="#8b5a34"/><polygon points="24,22 40,14 40,33 24,41" fill="#633d21"/><polygon points="11,26 14,27.5 14,30.5 11,29" fill="#6f4425"/><polygon points="18,32 21,33.5 21,36.5 18,35" fill="#a87247"/><polygon points="13,31 15.5,32.2 15.5,34.5 13,33.3" fill="#9ca3af" opacity="0.55"/><polygon points="28,31 31,29.5 31,32.5 28,34" fill="#4b2c16"/><polygon points="34,25 37,23.5 37,26.5 34,28" fill="#7d502e"/><polygon points="31,34 33.5,32.8 33.5,35.2 31,36.4" fill="#78716c" opacity="0.5"/><polygon points="8,14 24,22 24,27 20,25 20,28 16,26 16,23 12,21 12,24 8,20" fill="#4eb82e"/><polygon points="24,22 40,14 40,20 36,22 36,24.5 32,26.5 32,23 28,25 28,28 24,27" fill="#358b20"/><polygon points="24,6 40,14 24,22 8,14" fill="#6ad63e"/><polygon points="16,12 22,9 26,11 20,14" fill="#88ea5c"/><polygon points="26,14 32,11 35,12.5 29,15.5" fill="#54bd2c"/><polygon points="19,16 24,13.5 27,15 22,17.5" fill="#88ea5c"/><polyline points="8,14 24,22 40,14" stroke="rgba(255,255,255,0.28)" stroke-width="1" stroke-linejoin="round"/></svg>`,
    sword:   `<svg class="gp-ico" viewBox="0 0 48 48" fill="none"><ellipse cx="25" cy="42" rx="13" ry="3" fill="rgba(0,0,0,0.26)"/><polygon points="41,7 34,8 17,25 20,28 40,8" fill="#7ef9ff"/><polygon points="41,7 40,14 23,31 20,28" fill="#14b8d4"/><polygon points="40,14 39,16 24,31 23,31" fill="#0b7791"/><polygon points="38,10 22,26 20.5,24.5 36.5,8.5" fill="#e0feff"/><polygon points="13,22 26,35 24,37 11,24" fill="#163b4d"/><polygon points="15,20 28,33 26,35 13,22" fill="#26647d"/><polygon points="17.5,23.5 24.5,30.5 23,32 16,25" fill="#fbbf24"/><polygon points="16,29 19,32 13,38 10,35" fill="#a56a38"/><polygon points="17.5,30.5 19,32 13,38 11.5,36.5" fill="#6f4320"/><polygon points="10,35 13,38 10,41 7,38" fill="#38e8f5"/><polygon points="10,35 13,38 10,38" fill="#cffafe"/><polygon points="10,38 13,38 10,41" fill="#0d8ea8"/></svg>`,
    pickaxe: `<svg class="gp-ico" viewBox="0 0 48 48" fill="none"><ellipse cx="24" cy="42.5" rx="13" ry="2.8" fill="rgba(0,0,0,0.26)"/><polygon points="9,36 30,15 33,18 12,39" fill="#a86d3b"/><polygon points="10.5,37.5 31.5,16.5 33,18 12,39" fill="#6e421f"/><polygon points="8,38 10,40 12,39 9,36" fill="#4f2e14"/><polygon points="27,15 32,12 36,16 33,21 29,19" fill="#334155"/><polygon points="27,15 32,12 34,14 29,17" fill="#94a3b8"/><path d="M12 10 L21 7 L32 11 L37 16 L41 27 L38 36 L34 33 L35 25 L31 18 L23 13 L15 14 Z" fill="#18bfd9"/><path d="M12 10 L21 7 L32 11 L37 16 L41 27 L39 28 L35 18 L30 13 L21 9.5 L14 11.5 Z" fill="#8ff9ff"/><path d="M15 14 L23 13 L31 18 L35 25 L34 33 L38 36 L36 37.5 L31.5 33.5 L32.5 26 L29 19.5 L22.5 15.5 L14 16 Z" fill="#0c728c"/><polygon points="30,11.5 34,13.5 32,15.5 28,13.5" fill="#e0feff"/></svg>`,
    diamond: `<svg class="gp-ico" viewBox="0 0 48 48" fill="none"><ellipse cx="24" cy="42.5" rx="11" ry="2.8" fill="rgba(0,0,0,0.26)"/><polygon points="15,9 33,9 31,13 17,13" fill="#e6ffff"/><polygon points="15,9 17,13 14,19 6,19" fill="#b8fcff"/><polygon points="33,9 42,19 34,19 31,13" fill="#38d9f5"/><polygon points="17,13 31,13 34,19 14,19" fill="#8cf6ff"/><polygon points="6,19 14,19 24,40" fill="#1ec4e8"/><polygon points="14,19 34,19 24,40" fill="#0ea5d9"/><polygon points="34,19 42,19 24,40" fill="#076a99"/><polygon points="14,19 24,19 24,40" fill="rgba(255,255,255,0.14)"/><polygon points="13,11 14,13 16,14 14,15 13,17 12,15 10,14 12,13" fill="#ffffff"/></svg>`,
    creeper: `<svg class="gp-ico" viewBox="0 0 48 48" fill="none"><polygon points="24,44 43,35 37,32 24,38 11,33" fill="rgba(0,0,0,0.28)"/><polygon points="24,6 40,14 24,22 8,14" fill="#7be055"/><polygon points="15,12.5 20,10 24,12 19,14.5" fill="#95f070"/><polygon points="26,14 31,11.5 35,13.5 30,16" fill="#5ec43b"/><polygon points="8,14 24,22 24,41 8,33" fill="#4ec234"/><polygon points="9,16 13,18 13,21 9,19" fill="#69d94e"/><polygon points="19,21 23,23 23,26 19,24" fill="#3ea825"/><polygon points="9,28 12,29.5 12,33 9,31.5" fill="#3ea825"/><polygon points="24,22 40,14 40,33 24,41" fill="#2e871d"/><polygon points="27,24 31,22 31,26 27,28" fill="#236e15"/><polygon points="33,19 38,16.5 38,20.5 33,23" fill="#3c9e28"/><polygon points="32,29 36,27 36,31 32,33" fill="#236e15"/><polygon points="10.5,20.2 14.5,22.2 14.5,26.2 10.5,24.2" fill="#101810"/><polygon points="17.5,23.8 21.5,25.8 21.5,29.8 17.5,27.8" fill="#101810"/><polygon points="14.5,26.2 17.5,27.8 17.5,33.2 14.5,31.7" fill="#101810"/><polygon points="12.5,27.8 14.5,28.8 14.5,34.8 12.5,33.8" fill="#101810"/><polygon points="17.5,30.2 19.5,31.2 19.5,37.2 17.5,36.2" fill="#101810"/><polyline points="8,14 24,22 40,14" stroke="rgba(255,255,255,0.26)" stroke-width="1" stroke-linejoin="round"/></svg>`,
    potion:  `<svg class="gp-ico" viewBox="0 0 48 48" fill="none"><ellipse cx="24" cy="43" rx="12" ry="2.8" fill="rgba(0,0,0,0.26)"/><polygon points="20,6 24,6 24,12 20.8,12" fill="#d49557"/><polygon points="24,6 28,6 27.2,12 24,12" fill="#965e2b"/><rect x="18" y="11" width="12" height="3.2" rx="1.6" fill="#bae6fd"/><rect x="24" y="11" width="6" height="3.2" rx="1.5" fill="#7dd3fc"/><rect x="20.5" y="14" width="7" height="4.5" fill="#93c5fd" opacity="0.85"/><circle cx="24" cy="29.5" r="12.5" fill="#7cc4e0"/><circle cx="24" cy="29.5" r="11" fill="#1e293b" opacity="0.45"/><path d="M13.5 27.5 A10.7 10.7 0 1 0 34.5 27.5 Z" fill="#c026d3"/><path d="M24 27.5 L34.5 27.5 A10.7 10.7 0 0 1 24 40.2 Z" fill="#86198f"/><ellipse cx="24" cy="27.5" rx="10.5" ry="2.8" fill="#f0abfc"/><circle cx="19.5" cy="33" r="2" fill="#fae8ff" opacity="0.7"/><circle cx="26.5" cy="35.5" r="1.4" fill="#fae8ff" opacity="0.65"/><circle cx="23" cy="31" r="1.2" fill="#ffffff" opacity="0.8"/><path d="M16 24 A9 9 0 0 0 16.5 34.5" stroke="#ffffff" stroke-width="2.2" stroke-linecap="round" opacity="0.72"/><circle cx="17.5" cy="21.5" r="1.1" fill="#ffffff" opacity="0.85"/></svg>`,
    star:    `<svg class="gp-ico" viewBox="0 0 48 48" fill="none"><ellipse cx="24" cy="43" rx="10" ry="2.4" fill="rgba(0,0,0,0.22)"/><polygon points="24,6 24,24 19,17.5" fill="#fff7cc"/><polygon points="24,6 29,17.5 24,24" fill="#facc15"/><polygon points="29,17.5 41,19 24,24" fill="#fef08a"/><polygon points="41,19 31.5,27.5 24,24" fill="#f59e0b"/><polygon points="31.5,27.5 35,40 24,24" fill="#d97706"/><polygon points="35,40 24,33 24,24" fill="#b45309"/><polygon points="24,33 13,40 24,24" fill="#f59e0b"/><polygon points="13,40 16.5,27.5 24,24" fill="#eab308"/><polygon points="16.5,27.5 7,19 24,24" fill="#facc15"/><polygon points="7,19 19,17.5 24,24" fill="#fffbeb"/><polygon points="24,18 28.5,24 24,29.5 19.5,24" fill="#ffffff" opacity="0.85"/><polygon points="10,10 11,12 13,13 11,14 10,16 9,14 7,13 9,12" fill="#fef9c3"/><polygon points="39,10 39.8,11.6 41.4,12.4 39.8,13.2 39,14.8 38.2,13.2 36.6,12.4 38.2,11.6" fill="#fde047"/></svg>`,
    flame:   `<svg class="gp-ico" viewBox="0 0 48 48" fill="none"><ellipse cx="24" cy="43" rx="11.5" ry="2.6" fill="rgba(0,0,0,0.25)"/><path d="M25 6 C27 12 22 15 22 19 C22 21 24 22 26 21 C29 18 30 14 29 11 C35 15 38 22 37 29 C36 36 30.5 41 24 41 C16.5 41 11 35.5 11 28 C11 21 15 16 18 13 C17.5 16.5 19 18.5 20.5 17.5 C21 12.5 22.5 9 25 6 Z" fill="#ea580c"/><path d="M29 11 C35 15 38 22 37 29 C36 36 30.5 41 24 41 C28 38 31 33 31 27 C31 22 30 17 29 11 Z" fill="#c2290a"/><path d="M24 16 C26.5 20.5 32 23 32 30 C32 35.5 28.5 40 24 40 C19 40 15.5 35.5 15.5 30 C15.5 25.5 18.5 22.5 20.5 20.5 C20.5 23 22 23.5 23 22 C23.5 19.5 23.5 17.5 24 16 Z" fill="#fb923c"/><path d="M24 23 C26.5 26 28.5 28.5 28.5 32.5 C28.5 36.5 26.5 39 24 39 C21 39 19 36.5 19 32.5 C19 29 21.5 26 24 23 Z" fill="#facc15"/><path d="M24 29 C25.8 31 26.5 33 26.5 35 C26.5 37.2 25.4 38.5 24 38.5 C22.4 38.5 21.4 37.2 21.4 35 C21.4 33 22.4 31 24 29 Z" fill="#fef9c3"/><rect x="11" y="12" width="3" height="3" rx="0.6" fill="#fbbf24"/><rect x="35" y="10" width="2.8" height="2.8" rx="0.6" fill="#fb923c"/></svg>`,
    shield:  `<svg class="gp-ico" viewBox="0 0 48 48" fill="none"><ellipse cx="24" cy="43.5" rx="10" ry="2.4" fill="rgba(0,0,0,0.26)"/><polygon points="24,6 10,11 10,26 24,41 24,6" fill="#cbd5e1"/><polygon points="24,6 38,11 38,26 24,41 24,6" fill="#64748b"/><polygon points="24,9.5 13.5,13.5 13.5,25 24,37" fill="#a86d3b"/><polygon points="24,9.5 34.5,13.5 34.5,25 24,37" fill="#824e24"/><line x1="18.5" y1="11.6" x2="18.5" y2="30.8" stroke="#5c3518" stroke-width="1.2" opacity="0.55"/><line x1="24" y1="9.5" x2="24" y2="37" stroke="#5c3518" stroke-width="1.2" opacity="0.55"/><line x1="29.5" y1="11.6" x2="29.5" y2="30.8" stroke="#472710" stroke-width="1.2" opacity="0.55"/><circle cx="14.5" cy="14.5" r="1.2" fill="#f1f5f9"/><circle cx="33.5" cy="14.5" r="1.2" fill="#475569"/><circle cx="14.5" cy="24.2" r="1.2" fill="#f1f5f9"/><circle cx="33.5" cy="24.2" r="1.2" fill="#475569"/><polygon points="24,15.5 29.5,22 24,28.5 18.5,22" fill="#fbbf24"/><polygon points="24,17.2 24,26.8 20,22" fill="#34d399"/><polygon points="24,17.2 28,22 24,26.8" fill="#059669"/></svg>`,
    compass: `<svg class="gp-ico" viewBox="0 0 48 48" fill="none"><ellipse cx="24" cy="43" rx="13" ry="2.8" fill="rgba(0,0,0,0.26)"/><circle cx="24" cy="25" r="16.5" fill="#475569"/><circle cx="24" cy="23" r="16.5" fill="#94a3b8"/><path d="M11 14 A16.5 16.5 0 0 1 35 12" stroke="#e2e8f0" stroke-width="2" stroke-linecap="round"/><circle cx="24" cy="23" r="13.5" fill="#d97706"/><circle cx="24" cy="23" r="12" fill="#0f172a"/><circle cx="24" cy="23" r="10.2" stroke="#1e293b" stroke-width="1.2"/><rect x="23.2" y="12.2" width="1.6" height="3" rx="0.6" fill="#f8fafc"/><rect x="23.2" y="30.8" width="1.6" height="2.6" rx="0.6" fill="#64748b"/><rect x="13.2" y="22.2" width="2.6" height="1.6" rx="0.6" fill="#64748b"/><rect x="32.2" y="22.2" width="2.6" height="1.6" rx="0.6" fill="#64748b"/><polygon points="32.5,14.5 26.5,25.5 21.5,20.5" fill="#f87171"/><polygon points="32.5,14.5 26.5,25.5 24,23" fill="#dc2626"/><polygon points="15.5,31.5 21.5,20.5 26.5,25.5" fill="#f8fafc"/><polygon points="15.5,31.5 24,23 26.5,25.5" fill="#94a3b8"/><circle cx="24" cy="23" r="2.6" fill="#fbbf24"/><circle cx="23.4" cy="22.4" r="1" fill="#fef9c3"/></svg>`,
    rocket:  `<svg class="gp-ico" viewBox="0 0 48 48" fill="none"><ellipse cx="23" cy="43" rx="11" ry="2.6" fill="rgba(0,0,0,0.24)"/><polygon points="19,29 21,31 11,41 9,39" fill="#9a6337"/><polygon points="20,30 21,31 11,41 10,40" fill="#6b411f"/><polygon points="28,12 36,20 23,33 15,25" fill="#f8fafc"/><polygon points="32,16 36,20 23,33 19,29" fill="#cbd5e1"/><polygon points="26,14 34,22 30.5,25.5 22.5,17.5" fill="#ef4444"/><polygon points="30,18 34,22 30.5,25.5 26.5,21.5" fill="#b91c1c"/><polygon points="20.5,19.5 28.5,27.5 25,31 17,23" fill="#ef4444"/><polygon points="24.5,23.5 28.5,27.5 25,31 21,27" fill="#b91c1c"/><polygon points="15,25 23,33 21.5,34.5 13.5,26.5" fill="#fbbf24"/><polygon points="19,29 23,33 21.5,34.5 17.5,30.5" fill="#d97706"/><polygon points="40,8 26.5,10.5 32,16" fill="#f87171"/><polygon points="40,8 37.5,21.5 32,16" fill="#dc2626"/><polygon points="32,16 37.5,21.5 35.5,21.5 31,17" fill="#991b1b"/><rect x="13" y="33" width="3.5" height="3.5" rx="0.8" fill="#fef08a"/><rect x="8.5" y="31.5" width="2.8" height="2.8" rx="0.6" fill="#fb923c"/><rect x="15.5" y="38" width="2.8" height="2.8" rx="0.6" fill="#fbbf24"/></svg>`,
    book:    `<svg class="gp-ico" viewBox="0 0 48 48" fill="none"><polygon points="9,35 26,43.5 42,34.5 25,26.5" fill="rgba(0,0,0,0.26)"/><polygon points="9,30 26,38.5 40,30.5 23,22.5" fill="#3b1c73"/><polygon points="10,27 26,35 26,38.5 10,30.5" fill="#d8c6a5"/><polygon points="26,35 39,27.8 39,31.2 26,38.5" fill="#f5ebd6"/><line x1="27.5" y1="36" x2="38" y2="30" stroke="#c4b08b" stroke-width="0.9"/><polygon points="9,18 24,10 40,18 25,26" fill="#7c3aed"/><polygon points="9,18 25,26 26,34 10,26" fill="#5b21b6"/><polygon points="9,18 12,16.4 28,24.4 25,26" fill="#9355f7"/><polygon points="25,26 40,18 40,21 25,29" fill="#6d28d9"/><polygon points="24,13 33.5,17.8 24,22.6 14.5,17.8" fill="#6d28d9" stroke="#fbbf24" stroke-width="1.3"/><polygon points="24,15.4 27.6,17.8 24,20.2 20.4,17.8" fill="#fde047"/><polygon points="34,21.5 38.5,19.2 38.5,22 34,24.3" fill="#fbbf24"/><polygon points="36,10 37,11.8 38.8,12.8 37,13.8 36,15.6 35,13.8 33.2,12.8 35,11.8" fill="#f0abfc"/><polygon points="13,10 13.7,11.3 15,12 13.7,12.7 13,14 12.3,12.7 11,12 12.3,11.3" fill="#fef08a"/></svg>`,
    bolt:    `<svg class="gp-ico" viewBox="0 0 48 48" fill="none"><ellipse cx="24" cy="43" rx="10" ry="2.5" fill="rgba(0,0,0,0.24)"/><polygon points="31,7.5 14,27.5 25,27.5 21,42 39.5,21 28,21" fill="#c25e0a"/><polygon points="28,6 11,26 22,26 18,41 37,20 25,20" fill="#fbbf24"/><polygon points="28,6 11,26 17.5,26 26,14" fill="#fef08a"/><polygon points="25,20 37,20 18,41 22,26" fill="#f59e0b"/><polygon points="27.5,8.5 14.5,24 18,24 25.5,14" fill="#fffbeb"/></svg>`,
    crown:   `<svg class="gp-ico" viewBox="0 0 48 48" fill="none"><ellipse cx="24" cy="41.5" rx="15" ry="2.8" fill="rgba(0,0,0,0.26)"/><polygon points="11,30 16,17 24,23 32,17 37,30" fill="#92400e"/><polygon points="9,33 7,17 17,24 24,13 31,24 41,17 39,33" fill="#f59e0b"/><polygon points="9,33 7,17 17,24 24,13 24,33" fill="#facc15"/><polygon points="24,13 31,24 41,17 39,33 24,33" fill="#d97706"/><polygon points="17,24 24,13 24,27" fill="#fef08a"/><circle cx="7" cy="15.5" r="2.2" fill="#fde047"/><circle cx="24" cy="11.5" r="2.6" fill="#fef08a"/><circle cx="41" cy="15.5" r="2.2" fill="#f59e0b"/><rect x="9" y="31.5" width="30" height="3.2" rx="1" fill="#b91c1c"/><rect x="9" y="34.2" width="15" height="3.8" rx="1" fill="#fbbf24"/><rect x="24" y="34.2" width="15" height="3.8" rx="1" fill="#b45309"/><polygon points="24,22.5 27,26 24,29.5 21,26" fill="#10b981"/><polygon points="24,22.5 24,29.5 21,26" fill="#6ee7b7"/><polygon points="14.5,25.5 16.6,28 14.5,30.5 12.4,28" fill="#38bdf8"/><polygon points="33.5,25.5 35.6,28 33.5,30.5 31.4,28" fill="#fb7185"/></svg>`,
    anvil:   `<svg class="gp-ico" viewBox="0 0 48 48" fill="none"><polygon points="8,36 25,44 42,35 26,28" fill="rgba(0,0,0,0.28)"/><polygon points="10,33 25,40.5 25,36 10,28.5" fill="#475569"/><polygon points="25,40.5 39,33.5 39,29 25,36" fill="#1e293b"/><polygon points="10,28.5 24,21.5 39,29 25,36" fill="#64748b"/><polygon points="16,24 25,28.5 25,33.5 16,29" fill="#334155"/><polygon points="25,28.5 34,24 34,29 25,33.5" fill="#0f172a"/><polygon points="7,17 24,25.5 24,30 14,25 7,20" fill="#64748b"/><polygon points="24,25.5 41,17 41,22 24,30" fill="#334155"/><polygon points="7,17 24,9 41,17 24,25.5" fill="#94a3b8"/><polygon points="11,17 24,10.8 36,16.8 24,22.8" fill="#cbd5e1"/><polyline points="7,17 24,25.5 41,17" stroke="#e2e8f0" stroke-width="1" stroke-linejoin="round"/></svg>`,
    ender:   `<svg class="gp-ico" viewBox="0 0 48 48" fill="none"><ellipse cx="24" cy="42.5" rx="11.5" ry="2.6" fill="rgba(0,0,0,0.26)"/><circle cx="24" cy="23" r="16" fill="#0f4c5c"/><path d="M35.5 12 A16 16 0 0 1 12.5 34 A15 15 0 0 0 35.5 12 Z" fill="#072733"/><circle cx="21.5" cy="20.5" r="11.5" fill="#168aad" opacity="0.48"/><circle cx="24" cy="23" r="10.2" fill="#059669"/><circle cx="24" cy="23" r="8.2" fill="#34d399"/><circle cx="24" cy="23" r="5.6" fill="#a7f3d0"/><polygon points="24,13.5 27.6,23 24,32.5 20.4,23" fill="#061918"/><polygon points="24,17.5 25.4,23 24,28.5 22.6,23" fill="#134e4a" opacity="0.7"/><circle cx="17.5" cy="15.5" r="2.6" fill="#ffffff" opacity="0.88"/><circle cx="14.2" cy="19.5" r="1.2" fill="#ffffff" opacity="0.65"/></svg>`
  };

  const COLORS = ['#22c55e', '#22d3ee', '#3b82f6', '#a855f7', '#ec4899', '#f16436', '#f59e0b', '#ef4444'];
  const ICON_LABELS = {
    grass: 'Блок травы', sword: 'Алмазный меч', pickaxe: 'Кирка', diamond: 'Алмаз',
    creeper: 'Крипер', potion: 'Зелье', star: 'Звезда Незера', flame: 'Пламя',
    shield: 'Щит', compass: 'Компас', rocket: 'Фейерверк', book: 'Книга чар',
    bolt: 'Молния', crown: 'Корона', anvil: 'Наковальня', ender: 'Око Эндера'
  };

  const LOADER_ICONS = {
    Fabric:   `<img class="loader-ico pixel-ico" src="icons/fabric.png" alt="Fabric" />`,
    Quilt:    `<img class="loader-ico pixel-ico" src="icons/quilt.png" alt="Quilt" />`,
    Forge:    `<img class="loader-ico" src="icons/forge.png" alt="Forge" />`,
    NeoForge: `<img class="loader-ico pixel-ico" src="icons/neoforge.png" alt="NeoForge" />`,
    Vanilla:  `<img class="loader-ico pixel-ico" src="icons/vanilla.png" alt="Vanilla" />`
  };
  const PLATFORM_ICONS = {
    Modrinth:   `<img class="loader-ico" src="icons/modrinth.png" alt="Modrinth" />`,
    CurseForge: `<img class="loader-ico" src="icons/curseforge.png" alt="CurseForge" />`
  };

  const FALLBACK_CONTENT_ICONS = {
    mod: `<svg viewBox="0 0 24 24" fill="none" stroke-width="2"><path d="M12 2L2 7l10 5 10-5-10-5z"/><path d="M2 17l10 5 10-5"/><path d="M2 12l10 5 10-5"/></svg>`,
    resourcepack: `<svg viewBox="0 0 24 24" fill="none" stroke-width="2"><rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="8.5" cy="8.5" r="1.5"/><polyline points="21 15 16 10 5 21"/></svg>`,
    shader: `<svg viewBox="0 0 24 24" fill="none" stroke-width="2"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2"/></svg>`,
    datapack: `<svg viewBox="0 0 24 24" fill="none" stroke-width="2"><polygon points="12 2 21 7 21 17 12 22 3 17 3 7 12 2"/></svg>`
  };

  const CONTENT_LABELS = {
    mod: { plural: 'модов', placeholder: 'Sodium, Iris, Create, JEI...' },
    resourcepack: { plural: 'ресурспаков', placeholder: 'Faithful, Fresh Animations...' },
    shader: { plural: 'шейдеров', placeholder: 'Complementary, BSL, Photon...' },
    datapack: { plural: 'датапаков', placeholder: 'Terralith, Incendium...' },
  };

  let state = null;
  let activeNav = 'library';
  let browseContentType = 'mod';
  let lastPackType = 'resourcepack';
  let currentPlatform = 'Modrinth';

  let selectedLoader = 'Fabric';
  let vanillaTypeFilters = { release: true, snapshot: false, old_beta: false, old_alpha: false };
  let createIcon = 'grass';
  let createColor = 'auto';
  let createCustomIconPath = '';
  let createCustomIconUri = '';

  let detailInstId = null;
  let detailTab = 'mod';
  let detailItemsCache = [];
  let detailLogsCache = [];
  let detailUpdatesMap = {};
  let detailWorldsCache = [];
  let detailShotsCache = [];
  let currentLightboxShot = null;

  let mpLoaderFilter = 'all';
  let mpItems = [];
  let mpOffset = 0;
  let mpTotal = 0;
  let mpHasMore = false;
  let mpLoading = false;
  let mpSession = 0;

  let editInstId = null;
  let editIcon = 'grass';
  let editColor = 'auto';
  let editCustomIconUri = '';
  let pendingDeleteId = null;

  let lastSearchItems = [];
  let searchOffset = 0;
  let searchTotal = 0;
  let searchHasMore = false;
  let searchLoading = false;
  let searchSession = 0;

  function esc(str) {
    return String(str || '').replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
  }
  function fmtNum(n) {
    if (n >= 1e6) return (n / 1e6).toFixed(1) + 'M';
    if (n >= 1e3) return (n / 1e3).toFixed(1) + 'K';
    return String(n);
  }
  function fmtPlaytime(sec) {
    sec = Number(sec || 0);
    if (sec < 60) return sec > 0 ? 'Меньше минуты' : 'Ещё не запускалась';
    const mins = Math.floor(sec / 60);
    const h = Math.floor(mins / 60);
    const m = mins % 60;
    return h > 0 ? `${h} ч ${m} мин` : `${m} мин`;
  }
  function hexToRgba(hex, alpha) {
    const h = (hex || '#1bd96a').replace('#', '');
    const r = parseInt(h.substring(0, 2), 16) || 27;
    const g = parseInt(h.substring(2, 4), 16) || 217;
    const b = parseInt(h.substring(4, 6), 16) || 106;
    return `rgba(${r},${g},${b},${alpha})`;
  }
  function isDefaultInstColor(c) {
    const v = String(c || '').trim().toLowerCase();
    return !v || v === 'auto' || v === '#1bd96a';
  }
  function getIconSvg(key) {
    if (key === 'quilt') return ICONS.diamond;
    return ICONS[key] || ICONS.grass;
  }
  function renderInstBadgeContent(inst) {
    if (inst && inst.icon_uri) {
      return `<img class="inst-custom-icon" src="${inst.icon_uri}" alt="" />`;
    }
    return getIconSvg(inst ? inst.icon : 'grass');
  }

  function formatRamText(mb) {
    mb = Math.max(1024, Math.min(16384, Math.round(Number(mb || 4096) / 128) * 128));
    const gb = mb / 1024;
    const gbStr = Number.isInteger(gb) ? String(gb) : gb.toFixed(2).replace(/0$/, '');
    return `${mb} МБ • ${gbStr} ГБ`;
  }
  function updateRamUI(val) {
    const inp = document.getElementById('setRam');
    const lbl = document.getElementById('ramLabel');
    if (!inp || !lbl) return;
    const mb = Math.max(1024, Math.min(16384, Math.round(Number(val || 4096) / 128) * 128));
    inp.value = mb;
    const pct = ((mb - 1024) / (16384 - 1024)) * 100;
    inp.style.setProperty('--pct', pct.toFixed(2) + '%');
    lbl.textContent = formatRamText(mb);
    document.querySelectorAll('#ramPresets .ram-preset-btn').forEach(btn => {
      btn.classList.toggle('active', Number(btn.dataset.mb) === mb);
    });
  }
  function setRamPreset(mb) {
    updateRamUI(mb);
    autoSaveSettings(true);
  }

  // ---------------- Custom Theme-Aware Select Engine ----------------
  let activeDropdownSelect = null;
  let activeDropdownTrigger = null;

  function closeCustomDropdown() {
    const portal = document.getElementById('gpDropdownPortal');
    if (portal) {
      portal.classList.remove('open', 'flip-up');
      portal.innerHTML = '';
    }
    if (activeDropdownTrigger) {
      activeDropdownTrigger.classList.remove('open');
      activeDropdownTrigger.setAttribute('aria-expanded', 'false');
    }
    activeDropdownSelect = null;
    activeDropdownTrigger = null;
  }

  function upgradeSelect(selectIdOrEl) {
    const sel = typeof selectIdOrEl === 'string' ? document.getElementById(selectIdOrEl) : selectIdOrEl;
    if (!sel) return;
    if (sel.dataset.gpUpgraded === '1') {
      syncCustomSelect(sel);
      return;
    }
    sel.dataset.gpUpgraded = '1';
    sel.classList.add('gp-native-select');

    const wrap = document.createElement('div');
    wrap.className = 'gp-select-wrap';
    if (sel.id === 'targetInstanceSelect') wrap.style.minWidth = '220px';
    if (sel.id === 'sortSelect' || sel.id === 'mpSortSelect') wrap.style.minWidth = '185px';
    sel.parentNode.insertBefore(wrap, sel);
    wrap.appendChild(sel);

    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'gp-select-trigger';
    btn.setAttribute('aria-haspopup', 'listbox');
    btn.setAttribute('aria-expanded', 'false');
    btn.innerHTML = `<span class="gp-select-label"></span><svg class="gp-select-chev" viewBox="0 0 24 24" fill="none" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><polyline points="6 9 12 15 18 9"/></svg>`;
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      if (activeDropdownSelect === sel) {
        closeCustomDropdown();
      } else {
        openCustomDropdown(sel, btn);
      }
    });
    btn.addEventListener('keydown', (e) => {
      if (e.key === 'ArrowDown' || e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        openCustomDropdown(sel, btn);
      }
    });
    wrap.appendChild(btn);
    sel._gpTrigger = btn;
    syncCustomSelect(sel);
  }

  function syncCustomSelect(selectIdOrEl) {
    const sel = typeof selectIdOrEl === 'string' ? document.getElementById(selectIdOrEl) : selectIdOrEl;
    if (!sel || !sel._gpTrigger) return;
    const lbl = sel._gpTrigger.querySelector('.gp-select-label');
    const opt = sel.options[sel.selectedIndex] || sel.options[0];
    lbl.textContent = opt ? opt.textContent : '—';
  }

  function openCustomDropdown(sel, triggerBtn) {
    closeCustomDropdown();
    const portal = document.getElementById('gpDropdownPortal');
    if (!portal) return;

    const opts = Array.from(sel.options);
    if (!opts.length) return;

    activeDropdownSelect = sel;
    activeDropdownTrigger = triggerBtn;
    triggerBtn.classList.add('open');
    triggerBtn.setAttribute('aria-expanded', 'true');

    const checkSvg = `<svg class="gp-opt-check" viewBox="0 0 24 24" fill="none" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>`;
    portal.innerHTML = opts.map((o, idx) => {
      const selected = idx === sel.selectedIndex;
      return `<button type="button" class="gp-opt ${selected ? 'selected' : ''}" data-idx="${idx}" role="option" aria-selected="${selected}"><span class="gp-opt-text">${esc(o.textContent)}</span>${selected ? checkSvg : ''}</button>`;
    }).join('');

    portal.querySelectorAll('.gp-opt').forEach(btn => {
      btn.addEventListener('click', (e) => {
        e.stopPropagation();
        const idx = Number(btn.dataset.idx);
        const changed = sel.selectedIndex !== idx;
        sel.selectedIndex = idx;
        syncCustomSelect(sel);
        closeCustomDropdown();
        if (changed) sel.dispatchEvent(new Event('change', { bubbles: true }));
      });
    });

    const rect = triggerBtn.getBoundingClientRect();
    const width = Math.max(rect.width, 195);
    const spaceBelow = window.innerHeight - rect.bottom - 14;
    const spaceAbove = rect.top - 48;
    const flipUp = spaceBelow < 210 && spaceAbove > spaceBelow;
    const maxH = Math.max(120, Math.min(310, (flipUp ? spaceAbove : spaceBelow) - 8));

    portal.style.width = Math.min(width, window.innerWidth - 24) + 'px';
    portal.style.maxHeight = maxH + 'px';
    let left = rect.left;
    if (left + width > window.innerWidth - 12) left = Math.max(12, window.innerWidth - width - 12);
    portal.style.left = left + 'px';

    portal.classList.toggle('flip-up', flipUp);
    portal.classList.add('open');

    const realH = Math.min(portal.scrollHeight + 2, maxH);
    if (flipUp) {
      portal.style.top = Math.max(44, rect.top - realH - 6) + 'px';
    } else {
      portal.style.top = (rect.bottom + 6) + 'px';
    }

    const selEl = portal.querySelector('.gp-opt.selected');
    if (selEl) selEl.scrollIntoView({ block: 'nearest' });
  }

  function initAllCustomSelects() {
    ['targetInstanceSelect', 'sortSelect', 'mpSortSelect', 'newInstVersion', 'createCopySettingsFrom', 'rawZipVersion', 'editLoaderVersion'].forEach(upgradeSelect);
  }

  function setAmbient(hexColor) {
    const el = document.getElementById('ambientLayer');
    if (hexColor) el.style.setProperty('--ambient-color', hexToRgba(hexColor, 0.24));
    else el.style.removeProperty('--ambient-color');
  }

  function applyTheme(themeId, glowEnabled) {
    if (themeId === 'prism') {
      themeId = 'glass';
    } else if (!THEMES.some(t => t.id === themeId)) {
      themeId = 'emerald';
    }
    const root = document.documentElement;
    root.classList.add('theme-switching');
    root.setAttribute('data-theme', themeId);
    document.body.classList.toggle('no-glow', !glowEnabled);
    void root.offsetHeight;
    requestAnimationFrame(() => {
      requestAnimationFrame(() => root.classList.remove('theme-switching'));
    });
    renderThemeGrid(themeId);
  }

  function renderThemeGrid(activeTheme) {
    const grid = document.getElementById('themeGrid');
    if (!grid) return;
    grid.innerHTML = THEMES.map(t => {
      const previewStyle = t.isGlass
        ? `background: radial-gradient(circle at 18% 18%, rgba(14,165,233,0.34), transparent 58%), radial-gradient(circle at 86% 84%, rgba(16,185,129,0.28), transparent 58%), radial-gradient(circle at 65% 32%, rgba(30,64,175,0.26), transparent 62%), ${t.bg};`
        : `background: ${t.bg};`;
      const miniUiStyle = t.isGlass
        ? `background: ${t.card}; border: 1px solid rgba(255,255,255,0.08); border-top: 1px solid rgba(255,255,255,0.22); backdrop-filter: blur(10px) saturate(140%); -webkit-backdrop-filter: blur(10px) saturate(140%); box-shadow: inset 0 1px 0 rgba(255,255,255,0.18);`
        : `background: ${t.card};`;
      const icoStyle = `background: ${hexToRgba(t.accent, 0.24)}; border: 1px solid ${hexToRgba(t.accent, 0.55)};`;
      return `
        <button type="button" class="theme-card ${t.id === activeTheme ? 'active' : ''}" onclick="selectTheme('${t.id}')">
          <div class="theme-preview" style="${previewStyle}">
            <div class="theme-mini-ui" style="${miniUiStyle}">
              <div class="theme-mini-ico" style="${icoStyle}"></div>
              <div class="theme-mini-lines">
                <span class="theme-mini-l1"></span>
                <span class="theme-mini-l2"></span>
              </div>
            </div>
          </div>
          <div class="theme-footer">
            <span class="theme-radio"></span>
            <span class="theme-name">${t.name}</span>
          </div>
        </button>
      `;
    }).join('');
  }

  async function selectTheme(themeId) {
    const glow = false;
    applyTheme(themeId, glow);
    setAmbient(null);
    renderAll();
    state = await window.pywebview.api.set_theme(themeId, glow);
    renderAll();
  }

  async function previewGlowToggle(enabled) {
    document.body.classList.toggle('no-glow', !enabled);
    if (state) state = await window.pywebview.api.set_theme(state.theme, enabled);
  }

  function moveNavIndicator(viewKey) {
    const btn = document.querySelector(`.nav-btn[data-view="${viewKey}"]`);
    const ind = document.getElementById('navIndicator');
    if (!btn || !ind) return;
    ind.style.height = `${btn.offsetHeight}px`;
    ind.style.transform = `translateY(${btn.offsetTop}px)`;
  }

  function renderPicker(iconBoxId, colorBoxId, currentIconVal, currentColorVal, onIconSelect, onColorSelect) {
    const isCurDef = isDefaultInstColor(currentColorVal);
    document.getElementById(iconBoxId).innerHTML = Object.keys(ICONS).map(key => {
      const active = key === currentIconVal;
      const style = active
        ? (isCurDef
            ? `border-color:var(--accent);color:var(--accent);background:var(--accent-dim);`
            : `border-color:${currentColorVal};color:${currentColorVal};background:${hexToRgba(currentColorVal, 0.16)};`)
        : '';
      return `<button type="button" class="icon-opt ${active ? 'active' : ''}" style="${style}" title="${ICON_LABELS[key] || key}" onclick="${onIconSelect}('${key}')">${ICONS[key]}</button>`;
    }).join('');
    const curLower = String(currentColorVal || '').toLowerCase();
    const isCustomHex = !isCurDef && !COLORS.some(c => c.toLowerCase() === curLower);
    const autoDot = `<button type="button" class="color-dot color-dot-auto ${isCurDef ? 'active' : ''}" title="Цвет активной темы (авто)" onclick="${onColorSelect}('auto')"><svg viewBox="0 0 24 24" fill="none" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3l1.9 5.8L20 10.5l-5.2 3.2L16.5 20 12 16.4 7.5 20l1.7-6.3L4 10.5l6.1-1.7L12 3z"/></svg></button>`;
    const paletteDots = COLORS.map(c => {
      const active = !isCurDef && c.toLowerCase() === curLower;
      return `<button type="button" class="color-dot ${active ? 'active' : ''}" style="background:${c};" onclick="${onColorSelect}('${c}')"></button>`;
    }).join('');
    const customStyle = isCustomHex ? `background:${currentColorVal};` : '';
    const customVal = isCustomHex ? currentColorVal : '#22c55e';
    const customDot = `<label class="color-dot color-dot-custom ${isCustomHex ? 'active' : ''}" style="${customStyle}" title="Свой цвет"><svg viewBox="0 0 24 24" fill="none" stroke-width="2.4" stroke-linecap="round"><line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/></svg><input type="color" value="${customVal}" oninput="this.parentElement.style.background=this.value" onchange="${onColorSelect}(this.value)" /></label>`;
    document.getElementById(colorBoxId).innerHTML = autoDot + paletteDots + customDot;
  }

  function updateCreateCustomIconPreview() {
    const box = document.getElementById('createCustomIconPreview');
    const clr = document.getElementById('createCustomIconClear');
    const hint = document.getElementById('createCustomIconHint');
    if (!box) return;
    const isDef = isDefaultInstColor(createColor);
    box.style.borderColor = isDef ? 'var(--accent-glow)' : createColor;
    box.style.background = isDef ? 'var(--accent-dim)' : hexToRgba(createColor, 0.16);
    if (createCustomIconUri) {
      box.innerHTML = `<img src="${createCustomIconUri}" alt="" />`;
      box.style.borderColor = isDef ? 'var(--accent)' : createColor;
      if (clr) clr.style.display = 'inline-flex';
      if (hint) hint.textContent = 'Своя иконка выбрана (будет сохранена в сборку)';
    } else {
      box.innerHTML = getIconSvg(createIcon);
      box.style.color = isDef ? 'var(--accent)' : createColor;
      if (clr) clr.style.display = 'none';
      if (hint) hint.textContent = 'PNG, JPG, WEBP или GIF до 2 МБ';
    }
    if (typeof updateCreatePreview === 'function') updateCreatePreview();
  }
  async function pickCreateCustomIcon() {
    const res = await window.pywebview.api.pick_custom_icon_file();
    if (!res || !res.ok) {
      if (res && res.error) showToast(res.error, 'warn');
      return;
    }
    createCustomIconPath = res.path || '';
    createCustomIconUri = res.data_uri || '';
    updateCreateCustomIconPreview();
    showToast('Своя иконка выбрана');
  }
  function clearCreateCustomIcon() {
    createCustomIconPath = '';
    createCustomIconUri = '';
    updateCreateCustomIconPreview();
  }

  function updateEditCustomIconPreview() {
    const box = document.getElementById('editCustomIconPreview');
    const clr = document.getElementById('editCustomIconClear');
    if (!box) return;
    const content = box.querySelector('.edit-icon-content') || box;
    const isDef = isDefaultInstColor(editColor);
    box.style.borderColor = isDef ? 'var(--accent)' : editColor;
    box.style.background = isDef ? 'var(--accent-dim)' : hexToRgba(editColor, 0.16);
    if (editCustomIconUri) {
      content.innerHTML = `<img src="${editCustomIconUri}" alt="" />`;
      if (clr) clr.style.display = 'inline';
    } else {
      content.innerHTML = getIconSvg(editIcon);
      if (clr) clr.style.display = 'none';
    }
  }
  async function pickEditCustomIcon() {
    if (!editInstId) return;
    const res = await window.pywebview.api.choose_instance_icon(editInstId);
    if (!res || !res.ok) {
      if (res && res.error) showToast(res.error, 'warn');
      return;
    }
    state = res.state;
    editCustomIconUri = res.data_uri || '';
    updateEditCustomIconPreview();
    renderAll();
    showToast('Своя иконка установлена');
  }
  async function clearEditCustomIcon() {
    if (!editInstId) return;
    state = await window.pywebview.api.clear_instance_icon(editInstId);
    editCustomIconUri = '';
    updateEditCustomIconPreview();
    renderAll();
    showToast('Возвращена стандартная иконка');
  }

  function setCreateIcon(k) { createIcon = k; createCustomIconPath = ''; createCustomIconUri = ''; refreshCreatePicker(); }
  function setCreateColor(c) { createColor = c; refreshCreatePicker(); }
  function refreshCreatePicker() {
    renderPicker('createIconPicker', 'createColorPicker', createIcon, createColor, 'setCreateIcon', 'setCreateColor');
    updateCreateCustomIconPreview();
    if (typeof updateCreatePreview === 'function') updateCreatePreview();
  }

  function setEditIcon(k) { editIcon = k; refreshEditPicker(); }
  function setEditColor(c) { editColor = c; refreshEditPicker(); }
  function refreshEditPicker() { renderPicker('editIconPicker', 'editColorPicker', editIcon, editColor, 'setEditIcon', 'setEditColor'); updateEditCustomIconPreview(); }

  const TOAST_ICONS = {
    ok:    `<svg viewBox="0 0 24 24" fill="none" stroke-width="2.7" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>`,
    warn:  `<svg viewBox="0 0 24 24" fill="none" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><line x1="12" y1="8" x2="12" y2="12.5"/><line x1="12" y1="16.5" x2="12.01" y2="16.5"/></svg>`,
    error: `<svg viewBox="0 0 24 24" fill="none" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><line x1="17" y1="7" x2="7" y2="17"/><line x1="7" y1="7" x2="17" y2="17"/></svg>`
  };

  function dismissToast(el) {
    if (!el || el._dismissed) return;
    el._dismissed = true;
    clearTimeout(el._fadeTimer);
    clearTimeout(el._rmTimer);
    clearTimeout(el._bumpTimer);
    el.classList.remove('is-bumping');
    el.classList.add('is-leaving');
    el._rmTimer = setTimeout(() => el.remove(), 320);
  }

  function scheduleToastTimer(el, ms) {
    clearTimeout(el._fadeTimer);
    clearTimeout(el._rmTimer);
    el._remaining = ms;
    el._startedAt = Date.now();
    el._fadeTimer = setTimeout(() => dismissToast(el), ms);
  }

  window.showToast = function(msg, type = 'ok') {
    const box = document.getElementById('toasts');
    const text = String(msg ?? '');
    const kind = type === 'error' ? 'error' : type === 'warn' ? 'warn' : 'ok';
    const cls = 'toast ' + (kind === 'ok' ? '' : kind);
    const DURATION = 2600;
    let el = Array.from(box.children).find(c => !c._dismissed && c.dataset.msg === text);
    if (el) {
      el.className = cls;
      el.classList.remove('is-bumping');
      void el.offsetWidth;
      el.classList.add('is-bumping');
      clearTimeout(el._bumpTimer);
      el._bumpTimer = setTimeout(() => el.classList.remove('is-bumping'), 260);
      const ico = el.querySelector('.toast-ico');
      if (ico) ico.innerHTML = TOAST_ICONS[kind];
      const bar = el.querySelector('.toast-bar');
      if (bar) {
        bar.style.animation = 'none';
        void bar.offsetWidth;
        bar.style.animation = '';
      }
      box.appendChild(el);
    } else {
      el = document.createElement('div');
      el.className = cls;
      el.dataset.msg = text;
      el.title = 'Нажмите, чтобы закрыть';

      const ico = document.createElement('span');
      ico.className = 'toast-ico';
      ico.innerHTML = TOAST_ICONS[kind];

      const body = document.createElement('span');
      body.className = 'toast-text';
      body.textContent = text;

      const bar = document.createElement('span');
      bar.className = 'toast-bar';

      el.appendChild(ico);
      el.appendChild(body);
      el.appendChild(bar);

      el.addEventListener('click', () => dismissToast(el));
      el.addEventListener('mouseenter', () => {
        if (el._dismissed) return;
        clearTimeout(el._fadeTimer);
        el._remaining = Math.max(250, (el._remaining ?? DURATION) - (Date.now() - (el._startedAt || Date.now())));
      });
      el.addEventListener('mouseleave', () => {
        if (el._dismissed) return;
        scheduleToastTimer(el, el._remaining ?? 1200);
      });

      box.appendChild(el);
      const active = Array.from(box.children).filter(c => !c._dismissed);
      while (active.length > 3) {
        dismissToast(active.shift());
      }
    }
    scheduleToastTimer(el, DURATION);
  };

  let tbBusyActive = false;
  let tbBusyText = '';
  let tbBusyProgress = 0;

  function updateTitlebarStatusPill() {
    const pill = document.getElementById('tbStatusPill');
    const txt = document.getElementById('tbStatusText');
    const bar = document.getElementById('tbStatusBar');
    if (!pill || !txt || !bar) return;

    const runningId = state && state.running_inst_id;
    const runningInst = runningId ? (state.instances || []).find(i => i.id === runningId) : null;
    document.body.classList.toggle('has-active-dock', Boolean(runningInst || tbBusyActive));

    if (runningInst) {
      pill.classList.remove('is-busy');
      pill.classList.add('is-running');
      txt.textContent = `Играет: ${runningInst.name}`;
      pill.title = `Открыть логи запущенной сборки «${runningInst.name}»`;
      bar.style.width = '0%';
      return;
    }

    if (tbBusyActive) {
      pill.classList.remove('is-running');
      pill.classList.add('is-busy');
      const shortTxt = (tbBusyText || 'Загрузка...').replace(/\.{3}$/, '');
      const pct = Math.round(tbBusyProgress || 0);
      txt.textContent = pct > 0 && pct < 100 ? `${shortTxt} • ${pct}%` : shortTxt;
      pill.title = tbBusyText || 'Выполняется задача';
      bar.style.width = `${Math.max(4, Math.min(100, pct))}%`;
      return;
    }

    pill.classList.remove('is-running', 'is-busy');
    const cnt = (state && state.instances && state.instances.length) || 0;
    txt.textContent = cnt > 0 ? `Готов • ${cnt} сб.` : 'Готов к игре';
    pill.title = 'Перейти в библиотеку сборок';
    bar.style.width = '0%';
  }

  function onTitlebarStatusClick() {
    const runningId = state && state.running_inst_id;
    if (runningId) {
      openInstanceDetail(runningId).then(() => setDetailTab('logs'));
      return;
    }
    switchView('library');
  }

  let statusResetTimer = null;
  let statusFadeTimer = null;

  function clearStatusResetTimers() {
    if (statusResetTimer) {
      clearTimeout(statusResetTimer);
      statusResetTimer = null;
    }
    if (statusFadeTimer) {
      clearTimeout(statusFadeTimer);
      statusFadeTimer = null;
    }
  }

  function scheduleStatusReset(delayMs = 3500) {
    clearStatusResetTimers();
    statusResetTimer = setTimeout(() => {
      if (tbBusyActive) return;
      const runningId = state && state.running_inst_id;
      if (runningId) return;

      const pFill = document.getElementById('progressFill');
      const sText = document.getElementById('statusText');
      const dlPill = document.getElementById('dlSpeedPill');
      const sDot = document.getElementById('statusDot');

      // 1. Smoothly fade out progress bar, then reset to 0% width without rewind flash
      if (pFill) {
        pFill.style.opacity = '0';
        statusFadeTimer = setTimeout(() => {
          pFill.style.transition = 'none';
          pFill.style.width = '0%';
          void pFill.offsetWidth;
          pFill.style.transition = 'width 0.25s ease, opacity 0.45s ease';
          pFill.style.opacity = '1';
          tbBusyProgress = 0;
          updateTitlebarStatusPill();
        }, 450);
      }

      // 2. Smoothly return status text to default ("Готов к запуску")
      if (sText && sText.textContent !== 'Готов к запуску') {
        sText.style.opacity = '0.25';
        setTimeout(() => {
          sText.textContent = 'Готов к запуску';
          sText.style.opacity = '1';
        }, 220);
      }

      if (dlPill) {
        dlPill.classList.remove('active');
        dlPill.textContent = '';
      }

      if (sDot) {
        sDot.classList.remove('active');
      }

      tbBusyText = '';
      updateTitlebarStatusPill();
    }, delayMs);
  }

  window.onStatusUpdate = function(text, progress, active) {
    const sText = document.getElementById('statusText');
    const pFill = document.getElementById('progressFill');
    const sDot = document.getElementById('statusDot');

    if (sText) {
      sText.style.opacity = '1';
      sText.textContent = text;
    }

    if (progress !== null && progress !== undefined) {
      if (pFill) {
        pFill.style.opacity = '1';
        pFill.style.width = progress + '%';
      }
      tbBusyProgress = Number(progress) || 0;
    }

    if (active !== null && active !== undefined) {
      if (sDot) sDot.classList.toggle('active', Boolean(active));
      tbBusyActive = Boolean(active);
    }

    tbBusyText = text || '';
    updateTitlebarStatusPill();

    if (tbBusyActive) {
      clearStatusResetTimers();
      if (pFill) pFill.style.opacity = '1';
    } else {
      // Whenever active is false (completed task, error, or idle), schedule smooth reset in 3.5s
      scheduleStatusReset(3500);
    }
  };

  window.onVersionsLoaded = function(versions) {
    if (!state) return;
    state.versions = versions;
    populateVersionSelect();
  };

  window.onStateChanged = function() { refreshState(); };

  const MAX_LIVE_LOG_LINES = 600;
  let pendingLogLines = [];
  let logFlushRaf = null;

  function flushPendingLogs() {
    logFlushRaf = null;
    if (!pendingLogLines.length) return;
    const chunk = pendingLogLines;
    pendingLogLines = [];
    if (!document.getElementById('view-instance').classList.contains('active') || detailTab !== 'logs') return;
    const box = document.getElementById('liveLogBox');
    if (!box) return;
    const filtered = typeof logLineMatchesFilter === 'function' ? chunk.filter(logLineMatchesFilter) : chunk;
    if (typeof updateLogFilterCounts === 'function') updateLogFilterCounts();
    if (!filtered.length) return;
    const wasAtBottom = (box.scrollHeight - box.scrollTop - box.clientHeight) < 40;
    const emptyEl = box.querySelector('.log-empty-hint');
    if (emptyEl) emptyEl.remove();
    const html = filtered.map(formatLogLine).join('');
    box.insertAdjacentHTML('beforeend', html);
    while (box.childElementCount > MAX_LIVE_LOG_LINES) {
      box.firstElementChild.remove();
    }
    if (wasAtBottom) {
      box.scrollTop = box.scrollHeight;
    }
  }

  window.onLogLine = function(instId, line) {
    if (instId !== detailInstId) return;
    detailLogsCache.push(line);
    if (detailLogsCache.length > MAX_LIVE_LOG_LINES) {
      detailLogsCache.splice(0, detailLogsCache.length - MAX_LIVE_LOG_LINES);
    }
    if (document.getElementById('view-instance').classList.contains('active') && detailTab === 'logs') {
      pendingLogLines.push(line);
      if (pendingLogLines.length > MAX_LIVE_LOG_LINES) {
        pendingLogLines.splice(0, pendingLogLines.length - MAX_LIVE_LOG_LINES);
      }
      if (!logFlushRaf) {
        logFlushRaf = requestAnimationFrame(flushPendingLogs);
      }
    }
  };

  const RESIZE_CURSORS = {
    n: 'ns-resize', s: 'ns-resize',
    e: 'ew-resize', w: 'ew-resize',
    ne: 'nesw-resize', sw: 'nesw-resize',
    nw: 'nwse-resize', se: 'nwse-resize',
  };

  function startResize(e, edge) {
    if (e.button !== 0 || !window.pywebview) return;
    e.preventDefault();
    document.body.style.cursor = RESIZE_CURSORS[edge] || '';
    window.pywebview.api.win_start_resize(edge);
  }

  window.onResizeEnd = function() {
    document.body.style.cursor = '';
  };

  function onTitlebarMouseDown(e) {
    if (e.button !== 0 || e.detail >= 2) return;
    if (e.target.closest('button, a, input, select, textarea, [data-no-drag]')) return;
    if (!window.pywebview || !window.pywebview.api) return;
    e.preventDefault();
    if (window.pywebview.api.start_drag) {
      window.pywebview.api.start_drag();
    } else if (window.pywebview.api.win_start_drag) {
      window.pywebview.api.win_start_drag();
    }
  }

  function onTitlebarDblClick(e) {
    if (e.target.closest('button, a, input, select, textarea, [data-no-drag]')) return;
    toggleMaxWindow();
  }

  function syncMaxWindowUI(isMax) {
    const maxed = Boolean(isMax);
    document.body.classList.toggle('is-max', maxed);
    const btn = document.getElementById('winMaxBtn');
    if (btn) {
      btn.title = maxed ? 'Свернуть в окно' : 'Развернуть';
      btn.innerHTML = maxed
        ? `<svg viewBox="0 0 24 24" fill="none" stroke-width="2"><rect x="5" y="8" width="11" height="11" rx="1.5"/><path d="M8 8V6.5A1.5 1.5 0 0 1 9.5 5H17.5A1.5 1.5 0 0 1 19 6.5V14.5A1.5 1.5 0 0 1 17.5 16H16"/></svg>`
        : `<svg viewBox="0 0 24 24" fill="none" stroke-width="2"><rect x="5.5" y="5.5" width="13" height="13" rx="2.2"/></svg>`;
    }
  }

  window.onWindowStateChanged = function(isMax) {
    syncMaxWindowUI(isMax);
  };

  async function toggleMaxWindow() {
    if (!window.pywebview) return;
    const isMax = await window.pywebview.api.win_toggle_max();
    syncMaxWindowUI(isMax);
  }

  async function initApp() {
    initAllCustomSelects();
    refreshCreatePicker();
    state = await window.pywebview.api.get_state();
    if (state.theme === 'nord' || state.theme === 'gold') {
      state.theme = 'emerald';
      window.pywebview.api.set_theme('emerald', state.ambient_glow);
    }
    applyTheme(state.theme, state.ambient_glow);
    if (state.launcher_version) {
      const aboutVer = document.getElementById('aboutVerPill');
      if (aboutVer) aboutVer.textContent = 'v' + state.launcher_version;
    }
    renderAll();
    requestAnimationFrame(() => {
      moveNavIndicator('library');
      if (window.pywebview && window.pywebview.api && window.pywebview.api.win_show) {
        window.pywebview.api.win_show();
      }
    });

    if (state.sidebar_collapsed) {
      document.body.classList.add('sidebar-hidden');
    }

    setTimeout(() => { checkLauncherUpdates(true); }, 2200);

    const mainEl = document.getElementById('mainScroll');
    const scrollTopBtn = document.getElementById('scrollTopBtn');
    let scrollRafPending = false;
    mainEl.addEventListener('scroll', () => {
      if (activeDropdownSelect) closeCustomDropdown();
      if (scrollRafPending) return;
      scrollRafPending = true;
      requestAnimationFrame(() => {
        scrollRafPending = false;
        scrollTopBtn.classList.toggle('show', mainEl.scrollTop > 260);
        const nearBottom = mainEl.scrollTop + mainEl.clientHeight >= mainEl.scrollHeight - 280;
        if (!nearBottom) return;
        if (document.getElementById('view-browse').classList.contains('active') && searchHasMore && !searchLoading) {
          loadMoreItems();
        } else if (document.getElementById('view-modpacks').classList.contains('active') && mpHasMore && !mpLoading) {
          loadMoreModpacks();
        }
      });
    }, { passive: true });

    // Не закрываем модалку, если нажали внутри неё и отпустили курсор за пределами окна (на backdrop)
    let _modalMouseDownOnBackdrop = false;
    document.addEventListener('mousedown', (e) => {
      _modalMouseDownOnBackdrop = !!(e.target && e.target.classList && e.target.classList.contains('modal-backdrop'));
    }, true);
    document.addEventListener('click', (e) => {
      if (e.target && e.target.classList && e.target.classList.contains('modal-backdrop')) {
        const allow = _modalMouseDownOnBackdrop;
        _modalMouseDownOnBackdrop = false;
        if (!allow) {
          e.stopImmediatePropagation();
          e.stopPropagation();
        }
      }
    }, true);
    window.addEventListener('blur', () => { _modalMouseDownOnBackdrop = false; });

    // Горячие клавиши: Ctrl+B (панель), Ctrl+K (поиск), Esc (закрыть верхнее окно), ←/→ (фото)
    // Используем e.code для корректной работы на русской и других раскладках
    document.addEventListener('keydown', (e) => {
      if ((e.ctrlKey || e.metaKey) && e.code === 'KeyB') {
        e.preventDefault();
        toggleSidebar();
      } else if ((e.ctrlKey || e.metaKey) && e.code === 'KeyK') {
        e.preventDefault();
        openCommandPalette();
      } else if (e.altKey && e.code === 'ArrowLeft') {
        e.preventDefault();
        navBack();
      } else if (e.altKey && e.code === 'ArrowRight') {
        e.preventDefault();
        navForward();
      } else if (e.code === 'ArrowLeft' && document.getElementById('shotLightbox').classList.contains('open')) {
        e.preventDefault();
        stepLightbox(-1);
      } else if (e.code === 'ArrowRight' && document.getElementById('shotLightbox').classList.contains('open')) {
        e.preventDefault();
        stepLightbox(1);
      } else if ((e.ctrlKey || e.metaKey) && e.code === 'KeyC' && document.getElementById('shotLightbox').classList.contains('open')) {
        e.preventDefault();
        copyCurrentLightboxShot();
      } else if (e.code === 'Escape') {
        closeTopmostModal();
      }
    });
  }

  const msaHeadCache = {};

  function extractHeadFromSkinUri(skinUri) {
    return new Promise((resolve) => {
      if (!skinUri) { resolve(''); return; }
      const img = new Image();
      img.onload = () => {
        try {
          const c = document.createElement('canvas');
          c.width = 64;
          c.height = 64;
          const ctx = c.getContext('2d');
          ctx.imageSmoothingEnabled = false;
          // Базовый слой лица (8,8,8,8) + верхний слой шлема/волос (40,8,8,8)
          ctx.drawImage(img, 8, 8, 8, 8, 4, 4, 56, 56);
          ctx.drawImage(img, 40, 8, 8, 8, 0, 0, 64, 64);
          resolve(c.toDataURL('image/png'));
        } catch (_e) {
          resolve('');
        }
      };
      img.onerror = () => resolve('');
      img.src = skinUri;
    });
  }

  async function resolveMsaHead(username) {
    const key = String(username || '').toLowerCase();
    if (!key) return '';
    if (msaHeadCache[key]) return msaHeadCache[key];
    if (!window.pywebview) return '';
    try {
      const res = await window.pywebview.api.get_skin_texture(username, 'msa');
      if (res && res.ok && res.uri) {
        const head = await extractHeadFromSkinUri(res.uri);
        if (head) {
          msaHeadCache[key] = head;
          return head;
        }
      }
    } catch (_e) {}
    return '';
  }

  async function updateProfileSkin(username, accountType) {
    const clean = (username || '').trim();
    const isMsa = accountType === 'msa' && Boolean(clean);
    const dot = document.getElementById('accDot');
    const lbl = document.getElementById('accTypeLabel');
    const img = document.getElementById('accSkinImg');
    const fb = document.getElementById('accFallback');

    if (!clean) {
      document.getElementById('accName').textContent = 'Войти в аккаунт';
      if (fb) { fb.textContent = '?'; fb.style.display = 'grid'; }
      if (dot) dot.classList.remove('msa');
      if (lbl) lbl.textContent = 'Нажмите для входа';
      if (img) {
        img.dataset.loadedUser = '';
        img.style.opacity = '0';
        img.removeAttribute('src');
      }
      return;
    }

    document.getElementById('accName').textContent = clean;
    if (fb) fb.textContent = clean[0].toUpperCase();
    if (dot) dot.classList.toggle('msa', isMsa);
    if (lbl) lbl.textContent = isMsa ? 'Microsoft (лицензия)' : 'Оффлайн-профиль';

    const cacheTag = `${isMsa ? 'msa' : 'offline'}:${clean}`;
    if (img.dataset.loadedUser === cacheTag) return;
    img.dataset.loadedUser = cacheTag;

    if (isMsa) {
      img.classList.add('acc-head-pixel');
      const headUri = await resolveMsaHead(clean);
      if (img.dataset.loadedUser !== cacheTag) return;
      if (headUri) {
        img.src = headUri;
        return;
      }
    } else {
      img.classList.remove('acc-head-pixel');
    }
    img.src = `https://mc-heads.net/head/${encodeURIComponent(clean)}/64`;
  }

  function renderAll() {
    applyBrowseViewMode();
    updateProfileSkin(state.username || '', state.active_account_type || '');

    const nickEl = document.getElementById('setNick');
    const msaHint = document.getElementById('msaNickHint');
    const hasMsa = Boolean(state.has_msa_account);
    const hasActive = Boolean(state.has_active_account && state.username);
    const isMsaActive = state.active_account_type === 'msa';
    const canEditNick = hasMsa && state.active_account_type === 'offline';

    if (nickEl && document.activeElement !== nickEl) nickEl.value = state.username || '';
    if (nickEl) {
      nickEl.readOnly = !canEditNick;
      nickEl.style.opacity = canEditNick ? '1' : '0.72';
    }
    if (msaHint) {
      if (!hasActive) {
        msaHint.style.display = 'block';
        msaHint.style.color = '#fbbf24';
        msaHint.textContent = 'Войдите в лицензионный аккаунт Microsoft в окне профилей, чтобы запускать игру.';
      } else if (isMsaActive) {
        msaHint.style.display = 'block';
        msaHint.style.color = '#34d399';
        msaHint.textContent = 'Активен лицензионный аккаунт Microsoft — скин и авторизация подключены.';
      } else {
        msaHint.style.display = 'none';
      }
    }
    syncOfflinePaneUI();

    const ramInp = document.getElementById('setRam');
    if (ramInp && document.activeElement !== ramInp) {
      updateRamUI(state.ram_mb || Math.round((state.ram_gb || 4) * 1024));
    }
    const cfKeyEl = document.getElementById('setCfKey');
    if (cfKeyEl && document.activeElement !== cfKeyEl) cfKeyEl.value = state.cf_api_key || '';
    const javaEl = document.getElementById('setJava');
    if (javaEl && document.activeElement !== javaEl) javaEl.value = state.java_path || '';
    const mcDirEl = document.getElementById('setMcDir');
    if (mcDirEl && document.activeElement !== mcDirEl) mcDirEl.value = state.mc_dir || '';

    const glowEl = document.getElementById('setAmbientGlow');
    if (glowEl && document.activeElement !== glowEl) glowEl.checked = Boolean(state.ambient_glow);
    const autoDepsEl = document.getElementById('setAutoDeps');
    if (autoDepsEl && document.activeElement !== autoDepsEl) autoDepsEl.checked = state.auto_install_deps !== false;
    const hideEl = document.getElementById('setHideOnLaunch');
    if (hideEl && document.activeElement !== hideEl) hideEl.checked = Boolean(state.hide_on_launch);
    const rpcEl = document.getElementById('setDiscordRpc');
    if (rpcEl && document.activeElement !== rpcEl) rpcEl.checked = state.discord_rpc !== false;
    const autoTrEl = document.getElementById('setAutoTranslate');
    if (autoTrEl && document.activeElement !== autoTrEl && typeof isAutoTranslateEnabled === 'function') {
      autoTrEl.checked = isAutoTranslateEnabled();
    }
    const cfField = document.getElementById('cfKeyField');
    if (cfField) cfField.style.display = state.has_embedded_cf_key ? 'none' : 'block';
    document.getElementById('stopGameBtn').style.display = state.running_inst_id ? 'inline-flex' : 'none';

    applyCustomBackground(
      state.custom_bg_uri,
      state.custom_bg_dim,
      state.custom_bg_blur,
      state.custom_bg_pos_x,
      state.custom_bg_pos_y,
      state.custom_bg_scale
    );

    renderHero();
    renderInstances();
    populateTargetSelect();
    populateVersionSelect();
    if (typeof populateCreateCopySettingsSelect === 'function') populateCreateCopySettingsSelect();

    if (detailInstId && document.getElementById('view-instance').classList.contains('active')) {
      renderDetailHeader();
    }
    updateTitlebarStatusPill();
    updateTitlebarBreadcrumb();
  }

  // ---------------- Titlebar History Stack & Live Breadcrumbs ----------------
  let navHistory = [{ view: 'library', instId: null, packType: null }];
  let navHistIdx = 0;

  function _pushNavHistory(entry) {
    const cur = navHistory[navHistIdx];
    if (cur && cur.view === entry.view && cur.instId === entry.instId && cur.packType === entry.packType) {
      updateNavButtons();
      return;
    }
    navHistory = navHistory.slice(0, navHistIdx + 1);
    navHistory.push(entry);
    if (navHistory.length > 40) navHistory.shift();
    navHistIdx = navHistory.length - 1;
    updateNavButtons();
  }

  function updateNavButtons() {
    const b = document.getElementById('tbBackBtn');
    const f = document.getElementById('tbFwdBtn');
    if (b) b.disabled = navHistIdx <= 0;
    if (f) f.disabled = navHistIdx >= navHistory.length - 1;
  }

  async function _applyNavEntry(entry) {
    if (!entry) return;
    if (entry.view === 'instance' && entry.instId) {
      const exists = state && (state.instances || []).some(i => i.id === entry.instId);
      if (exists) {
        await openInstanceDetail(entry.instId, true);
        updateNavButtons();
        return;
      }
      switchView('library', null, null, true);
      updateNavButtons();
      return;
    }
    switchView(entry.view, null, entry.packType || null, true);
    updateNavButtons();
  }

  function navBack() {
    if (navHistIdx <= 0) return;
    navHistIdx -= 1;
    _applyNavEntry(navHistory[navHistIdx]);
  }

  function navForward() {
    if (navHistIdx >= navHistory.length - 1) return;
    navHistIdx += 1;
    _applyNavEntry(navHistory[navHistIdx]);
  }

  function updateTitlebarBreadcrumb() {
    const el = document.getElementById('tbBreadcrumb');
    if (!el) return;
    if (activeNav === 'library') {
      el.innerHTML = `<span class="tb-crumb-cur">Библиотека</span>`;
    } else if (activeNav === 'instance') {
      const inst = state && (state.instances || []).find(i => i.id === detailInstId);
      const col = (inst && inst.color) || 'var(--accent)';
      const nm = inst ? inst.name : 'Сборка';
      el.innerHTML = `
        <button type="button" class="tb-crumb-link" onclick="switchView('library')">Библиотека</button>
        <span class="tb-crumb-sep">›</span>
        <span class="tb-crumb-cur"><span class="tb-crumb-dot" style="background:${col};box-shadow:0 0 8px ${col};"></span>${esc(nm)}</span>
      `;
    } else if (activeNav === 'mods') {
      const pico = PLATFORM_ICONS[currentPlatform] || '';
      el.innerHTML = `
        <span class="tb-crumb-cur" style="color:var(--muted);">Поиск модов</span>
        <span class="tb-crumb-sep">›</span>
        <span class="tb-crumb-cur">${pico}${esc(currentPlatform)}</span>
      `;
    } else if (activeNav === 'packs') {
      const pNames = { resourcepack: 'Ресурспаки', shader: 'Шейдеры', datapack: 'Датапаки' };
      el.innerHTML = `
        <span class="tb-crumb-cur" style="color:var(--muted);">Ресурсы</span>
        <span class="tb-crumb-sep">›</span>
        <span class="tb-crumb-cur">${esc(pNames[browseContentType] || 'Ресурспаки')}</span>
      `;
    } else if (activeNav === 'modpacks') {
      const p = (typeof mpPlatform !== 'undefined' && mpPlatform) ? mpPlatform : 'Modrinth';
      el.innerHTML = `<span class="tb-crumb-cur" style="color:var(--muted);">Модпаки</span><span class="tb-crumb-sep">›</span><span class="tb-crumb-cur">${PLATFORM_ICONS[p] || ''}${esc(p)}</span>`;
    } else if (activeNav === 'create') {
      el.innerHTML = `<span class="tb-crumb-cur">Создать сборку</span>`;
    } else if (activeNav === 'settings') {
      el.innerHTML = `<span class="tb-crumb-cur">Настройки</span>`;
    }
  }

  function switchView(name, preferInstId = null, preferPackType = null, _fromHistory = false) {
    activeNav = name;
    document.querySelectorAll('.view').forEach(v => v.classList.remove('active'));
    const navTarget = name === 'instance' ? 'library' : name;
    document.querySelectorAll('.nav-btn').forEach(b => b.classList.toggle('active', b.dataset.view === navTarget));
    moveNavIndicator(navTarget);
    document.getElementById('mainScroll').scrollTop = 0;

    if (name === 'mods' || name === 'packs') {
      document.getElementById('view-browse').classList.add('active');
      const isPacks = name === 'packs';
      document.getElementById('packTypeTabs').style.display = isPacks ? 'flex' : 'none';
      document.getElementById('browseTitle').textContent = isPacks ? 'Ресурсы и шейдеры' : 'Поиск модов';
      if (isPacks) {
        browseContentType = preferPackType || lastPackType;
        lastPackType = browseContentType;
        document.querySelectorAll('#packTypeTabs .sub-tab').forEach(t =>
          t.classList.toggle('active', t.dataset.ctype === browseContentType)
        );
      } else {
        browseContentType = 'mod';
      }
      document.getElementById('searchInput').placeholder = CONTENT_LABELS[browseContentType].placeholder;
      setAmbient(currentPlatform === 'CurseForge' ? '#f16436' : null);
      if (typeof renderBrowseFilterChips === 'function') renderBrowseFilterChips();
      populateTargetSelect(preferInstId);
      runSearch(true);
    } else if (name === 'modpacks') {
      setAmbient(null);
      document.getElementById('view-modpacks').classList.add('active');
      if (!mpItems.length) runModpackSearch(true);
    } else if (name === 'instance') {
      document.getElementById('view-instance').classList.add('active');
    } else {
      setAmbient(null);
      document.getElementById('view-' + name).classList.add('active');
    }
    if (!_fromHistory) {
      _pushNavHistory({
        view: name,
        instId: name === 'instance' ? detailInstId : null,
        packType: name === 'packs' ? browseContentType : null
      });
    } else {
      updateNavButtons();
    }
    updateTitlebarBreadcrumb();
  }

  function setPackType(ctype) {
    browseContentType = ctype;
    lastPackType = ctype;
    if (typeof browseCategory !== 'undefined') browseCategory = '';
    if (typeof browseEnv !== 'undefined') browseEnv = 'all';
    document.querySelectorAll('#packTypeTabs .sub-tab').forEach(t =>
      t.classList.toggle('active', t.dataset.ctype === ctype)
    );
    document.getElementById('searchInput').placeholder = CONTENT_LABELS[ctype].placeholder;
    if (typeof renderBrowseFilterChips === 'function') renderBrowseFilterChips();
    updateTitlebarBreadcrumb();
    runSearch(true);
  }

  async function refreshState() {
    state = await window.pywebview.api.get_state();
    renderAll();
  }

