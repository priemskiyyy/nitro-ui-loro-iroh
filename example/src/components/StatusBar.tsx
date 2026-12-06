import type React from "react";
import { useState } from "react";
import { type Network, useShared } from "nitro-ui-loro-iroh";
import { Text, View } from "nitro-ui-renderer";

import MeasureButton from "components/MeasureButton";
import OnlineSwitch from "components/OnlineSwitch";
import { BOARD_DOCUMENT } from "constants/BOARD_DOCUMENT";
import { COLORS } from "constants/COLORS";
import { assertUnreachable } from "utils/assertUnreachable";

const StatusBar: React.FunctionComponent = () => {
  const network = useShared(BOARD_DOCUMENT.network);
  const isOnline = network.status !== "OFFLINE";
  const [measurement, setMeasurement] = useState<string | null>(null);

  return (
    <View layout={{ flexDirection: "row", alignItems: "center", gap: 10 }}>
      <View layout={{ flex: 1, gap: 2 }}>
        <Text fontSize={22} fontWeight="bold" color={COLORS.INK}>
          Loro × iroh
        </Text>
        <View layout={{ flexDirection: "row", alignItems: "center", gap: 6 }}>
          <View
            layout={{ width: 8, height: 8 }}
            style={{
              background:
                network.status === "LINKED" ? COLORS.LINKED : COLORS.APART,
              cornerRadius: 4,
            }}
          />
          <Text fontSize={14} color={COLORS.INK_SOFT}>
            {statusText(network)}
          </Text>
        </View>
        {measurement === null ? null : (
          <Text fontSize={12} color={COLORS.INK_SOFT}>
            {measurement}
          </Text>
        )}
      </View>
      <MeasureButton onMeasured={setMeasurement} />
      <OnlineSwitch
        isOnline={isOnline}
        onChange={BOARD_DOCUMENT.network.setOnline}
      />
    </View>
  );
};

const statusText = ({ status, linkCount }: Network) => {
  if (status === "IDLE") {
    return "Opening…";
  }
  if (status === "OFFLINE") {
    return "Offline: edits wait here";
  }
  if (status === "SEARCHING") {
    return "Looking for phones nearby…";
  }
  if (status === "LINKED") {
    return linkCount === 1
      ? "Linked to 1 phone, directly"
      : `Linked to ${String(linkCount)} phones, directly`;
  }
  return assertUnreachable(status);
};

export default StatusBar;
