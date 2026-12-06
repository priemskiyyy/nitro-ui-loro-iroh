import type React from "react";
import { Text, View } from "nitro-ui-renderer";

import { COLORS } from "constants/COLORS";
import { useTapGesture } from "hooks/useTapGesture";

type AddCardButtonProps = {
  onPress: () => void;
};

const AddCardButton: React.FunctionComponent<AddCardButtonProps> = ({
  onPress,
}) => {
  const tap = useTapGesture(onPress);

  return (
    <View
      layout={{
        position: "absolute",
        right: 12,
        bottom: 12,
        width: 52,
        height: 52,
        alignItems: "center",
        justifyContent: "center",
      }}
      style={{ background: COLORS.INK, cornerRadius: 26 }}
      gestureRecognizers={tap}
    >
      <Text fontSize={28} color={COLORS.WHITE}>
        +
      </Text>
    </View>
  );
};

export default AddCardButton;
