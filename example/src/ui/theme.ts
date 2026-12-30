import { StyleSheet } from 'react-native';

/** Every colour the example uses. Text pairs meet WCAG AA contrast on `background` and `surface`. */
export const color = {
  background: '#101014',
  surface: '#1c1c23',
  field: '#26262f',
  text: '#ffffff',
  textMuted: '#c9c9d1',
  placeholder: '#9a9aa6',
  accent: '#f2f2f5',
  onAccent: '#101014',
  secondary: '#2c2c36',
  onSecondary: '#ffffff',
  danger: '#ff9a8a',
  onDanger: '#2a0d08',
} as const;

export const space = { xs: 6, sm: 10, md: 16, lg: 24, xl: 32 } as const;
export const radius = { sm: 8, md: 12 } as const;

/** The smallest touch target, in points, on both platforms. */
export const minTarget = 48;

export const type = StyleSheet.create({
  title: { color: color.text, fontSize: 28, fontWeight: '700' },
  heading: { color: color.text, fontSize: 22, fontWeight: '600' },
  body: { color: color.text, fontSize: 16, lineHeight: 23 },
  muted: { color: color.textMuted, fontSize: 15, lineHeight: 21 },
  error: { color: color.danger, fontSize: 16, lineHeight: 23 },
  label: { fontSize: 16, fontWeight: '600', textAlign: 'center' },
});

export const layout = StyleSheet.create({
  screen: { flex: 1, backgroundColor: color.background },
  scroll: { paddingHorizontal: space.lg, paddingTop: 72, paddingBottom: 56, gap: space.md },
  field: {
    minHeight: minTarget,
    backgroundColor: color.field,
    color: color.text,
    fontSize: 16,
    paddingHorizontal: space.md,
    borderRadius: radius.md,
  },
  row: { flexDirection: 'row', flexWrap: 'wrap', gap: space.sm },
});
