import { ActivityIndicator, Pressable, Text, View } from 'react-native';
import { color, minTarget, radius, space, type } from './theme';

const variants = {
  primary: { background: color.accent, text: color.onAccent },
  secondary: { background: color.secondary, text: color.onSecondary },
  danger: { background: color.danger, text: color.onDanger },
} as const;

/** The example's one button. Screen readers hear it as a button, and as busy while `busy` is set. */
export function Action({
  title,
  onPress,
  variant = 'primary',
  disabled = false,
  busy = false,
  hint,
}: {
  title: string;
  onPress: () => void;
  variant?: keyof typeof variants;
  disabled?: boolean;
  busy?: boolean;
  hint?: string;
}) {
  const { background, text } = variants[variant];
  const inactive = disabled || busy;
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityHint={hint}
      accessibilityState={{ disabled: inactive, busy }}
      disabled={inactive}
      onPress={onPress}
      style={({ pressed }) => ({
        minHeight: minTarget,
        justifyContent: 'center',
        paddingHorizontal: space.md + 2,
        borderRadius: radius.sm,
        backgroundColor: background,
        opacity: inactive ? 0.45 : pressed ? 0.75 : 1,
      })}
    >
      <View style={{ flexDirection: 'row', justifyContent: 'center', alignItems: 'center', gap: space.sm }}>
        {busy && <ActivityIndicator color={text} />}
        <Text style={[type.label, { color: text }]}>{title}</Text>
      </View>
    </Pressable>
  );
}
