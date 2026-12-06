import type React from "react";
import { useState } from "react";
import { Text, View } from "nitro-ui-renderer";

import { COLORS } from "constants/COLORS";
import { useTapGesture } from "hooks/useTapGesture";
import { measure } from "utils/measure";

type MeasureButtonProps = {
  onMeasured: (summary: string) => void;
};

/** Times the network with the other phone, for the numbers the README reports. */
const MeasureButton: React.FunctionComponent<MeasureButtonProps> = ({
  onMeasured,
}) => {
  const [isMeasuring, setIsMeasuring] = useState(false);

  const tap = useTapGesture(() => {
    if (isMeasuring) {
      return;
    }
    setIsMeasuring(true);
    onMeasured("Measuring: keep both phones open…");
    measure().then(
      (summary) => {
        setIsMeasuring(false);
        onMeasured(summary);
      },
      (error: unknown) => {
        setIsMeasuring(false);
        onMeasured(
          error instanceof Error ? error.message : "The measurement failed."
        );
      }
    );
  });

  return (
    <View
      layout={{
        width: 36,
        height: 36,
        alignItems: "center",
        justifyContent: "center",
        borderWidth: 1,
      }}
      style={{
        background: COLORS.PAPER,
        cornerRadius: 18,
        borderColor: COLORS.LINE,
      }}
      gestureRecognizers={tap}
    >
      <Text fontSize={16} color={COLORS.INK}>
        ⏱
      </Text>
    </View>
  );
};

export default MeasureButton;
