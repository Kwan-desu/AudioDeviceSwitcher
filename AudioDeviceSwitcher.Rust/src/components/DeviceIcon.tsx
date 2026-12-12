import {
  Bluetooth,
  Headphones,
  Monitor,
  SpeakerHigh,
} from "@phosphor-icons/react";
import type { DeviceKind } from "../types";

interface DeviceIconProps {
  kind: DeviceKind;
  size?: number;
  weight?: "regular" | "bold" | "duotone" | "fill";
  className?: string;
}

export function DeviceIcon({
  kind,
  size = 16,
  weight = "duotone",
  className = "",
}: DeviceIconProps) {
  switch (kind) {
    case "headphones":
      return <Headphones size={size} weight={weight} className={className} />;
    case "monitor":
      return <Monitor size={size} weight={weight} className={className} />;
    case "bluetooth":
      return <Bluetooth size={size} weight={weight} className={className} />;
    default:
      return <SpeakerHigh size={size} weight={weight} className={className} />;
  }
}
