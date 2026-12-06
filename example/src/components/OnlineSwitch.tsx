import type React from "react";
import { Text, View } from "nitro-ui-renderer";

import { COLORS } from "constants/COLORS";
import { useTapGesture } from "hooks/useTapGesture";

type OnlineSwitchProps = {
  isOnline: boolean;
  onChange: (isOnline: boolean) => void;
};

// Simulators have no airplane mode, so this takes the phone off the network in the app instead.
const OnlineSwitch: React.FunctionComponent<OnlineSwitchProps> = ({
  isOnline,
  onChange,
}) => {
  const tap = useTapGesture(() => {
    onChange(!isOnline);
  });

  return (
    <View
      layout={{
        paddingHorizontal: 14,
        height: 36,
        justifyContent: "center",
        borderWidth: 1,
      }}
      style={{
        background: isOnline ? COLORS.PAPER : COLORS.INK,
        cornerRadius: 18,
        borderColor: COLORS.LINE,
      }}
      gestureRecognizers={tap}
    >
      <Text fontSize={15} color={isOnline ? COLORS.INK : COLORS.WHITE}>
        {isOnline ? "✈︎ Go offline" : "✈︎ Offline"}
      </Text>
    </View>
  );
};

export default OnlineSwitch;
