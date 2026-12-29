import { Pressable, Text } from 'react-native';
export function Action({
  title,
  onPress,
  disabled = false,
}: {
  title: string;
  onPress: () => void;
  disabled?: boolean;
}) {
  return (
    <Pressable
      accessibilityRole="button"
      disabled={disabled}
      onPress={onPress}
      style={({ pressed }) => ({
        backgroundColor: '#223a43',
        opacity: disabled ? 0.4 : pressed ? 0.7 : 1,
        borderRadius: 16,
        padding: 15,
        minHeight: 48,
      })}
    >
      <Text style={{ fontWeight: '600', color: '#ceffeb', textAlign: 'center' }}>{title}</Text>
    </Pressable>
  );
}
