import java.awt.Color;
import java.awt.SystemColor;

public class SystemColorProbe {
    public static void main(String[] args) {
        SystemColor[] colors = {
            SystemColor.desktop, SystemColor.activeCaption, SystemColor.activeCaptionText,
            SystemColor.activeCaptionBorder, SystemColor.inactiveCaption,
            SystemColor.inactiveCaptionText, SystemColor.inactiveCaptionBorder,
            SystemColor.window, SystemColor.windowBorder, SystemColor.windowText,
            SystemColor.menu, SystemColor.menuText, SystemColor.text, SystemColor.textText,
            SystemColor.textHighlight, SystemColor.textHighlightText, SystemColor.textInactiveText,
            SystemColor.control, SystemColor.controlText, SystemColor.controlHighlight,
            SystemColor.controlLtHighlight, SystemColor.controlShadow, SystemColor.controlDkShadow,
            SystemColor.scrollbar, SystemColor.info, SystemColor.infoText
        };
        if (colors.length != SystemColor.NUM_COLORS) throw new AssertionError();
        for (Color color : colors) {
            System.out.println(color.toString() + ":" + color.getRGB() + ":" + color.hashCode());
            if (!color.equals(new Color(color.getRGB())) || color.getAlpha() != 255)
                throw new AssertionError();
        }
        if (colors[SystemColor.CONTROL_LT_HIGHLIGHT] != SystemColor.controlLtHighlight
                || SystemColor.window == SystemColor.activeCaptionText
                || !SystemColor.window.equals(SystemColor.activeCaptionText)
                || !SystemColor.window.equals(Color.white)) throw new AssertionError();
        System.out.println(SystemColor.desktop.brighter().toString());
    }
}
