import java.awt.Color;
import java.awt.SystemColor;
import java.awt.color.ColorSpace;
import java.awt.color.ICC_ColorSpace;
import java.awt.color.ICC_Profile;
import java.io.*;
import java.util.Arrays;

public class ColorSerialProbe {
    private static final Color[] COLORS = {
        new Color(0x12345678, true), new Color(0.123f, 0.456f, 0.789f, 0.222f),
        new Color(0.1f, 0.2f, 0.3f), Color.RED,
        SystemColor.desktop, SystemColor.activeCaption, SystemColor.activeCaptionText,
        SystemColor.activeCaptionBorder, SystemColor.inactiveCaption,
        SystemColor.inactiveCaptionText, SystemColor.inactiveCaptionBorder,
        SystemColor.window, SystemColor.windowBorder, SystemColor.windowText,
        SystemColor.menu, SystemColor.menuText, SystemColor.text, SystemColor.textText,
        SystemColor.textHighlight, SystemColor.textHighlightText, SystemColor.textInactiveText,
        SystemColor.control, SystemColor.controlText, SystemColor.controlHighlight,
        SystemColor.controlLtHighlight, SystemColor.controlShadow, SystemColor.controlDkShadow,
        SystemColor.scrollbar, SystemColor.info, SystemColor.infoText,
        SystemColor.control
    };

    private static void write(ObjectOutputStream out) throws IOException {
        COLORS[0].getColorSpace();
        for (Color color : COLORS) out.writeObject(color);
        out.writeObject(COLORS[1]);
        ColorSpace gray = ColorSpace.getInstance(ColorSpace.CS_GRAY);
        out.writeObject(new Color(gray, new float[]{0.25f}, 0.75f));
        out.writeObject(gray);
        out.writeObject(ColorSpace.getInstance(ColorSpace.CS_CIEXYZ));
        out.writeObject(ColorSpace.getInstance(ColorSpace.CS_LINEAR_RGB));
        out.writeObject(ColorSpace.getInstance(ColorSpace.CS_PYCC));
        System.out.println(SystemColor.control + " " + SystemColor.control.getRGB());
    }

    private static void read(ObjectInputStream in) throws Exception {
        Color saved = null;
        for (int i = 0; i < COLORS.length; i++) {
            Color expected = COLORS[i];
            Color color = (Color) in.readObject();
            if (i == 1) saved = color;
            if ((expected instanceof SystemColor) && expected != color)
                throw new AssertionError("palette index " + i);
            if (!expected.equals(color) || !Arrays.equals(expected.getRGBComponents(null), color.getRGBComponents(null))
                    || !Arrays.equals(expected.getComponents(null), color.getComponents(null)))
                throw new AssertionError("components " + i);
            System.out.println(color + " " + color.getRGB() + " " + Arrays.toString(color.getComponents(null)));
        }
        if (in.readObject() != saved) throw new AssertionError("shared color");
        Color gray = (Color) in.readObject();
        ICC_ColorSpace space = (ICC_ColorSpace) in.readObject();
        if (space != gray.getColorSpace() || space.getProfile() != ICC_Profile.getInstance(ColorSpace.CS_GRAY)
                || !Arrays.equals(gray.getComponents(null), new float[]{0.25f, 0.75f}))
            throw new AssertionError("gray color space");
        System.out.println(gray.getRGB() + " " + Arrays.toString(space.toRGB(new float[]{0.25f})));
        ColorSpace xyz = (ColorSpace) in.readObject();
        System.out.println(xyz.getType() + " " + xyz.getNumComponents() + " " + xyz.getMaxValue(1));
        for (int id : new int[]{ColorSpace.CS_LINEAR_RGB, ColorSpace.CS_PYCC}) {
            ICC_ColorSpace restored = (ICC_ColorSpace) in.readObject();
            if (restored.getProfile() != ICC_Profile.getInstance(id))
                throw new AssertionError("ICC profile " + id);
        }
    }

    public static void main(String[] args) throws Exception {
        if ("write".equals(args[0])) {
            try (ObjectOutputStream out = new ObjectOutputStream(new FileOutputStream(args[1]))) {
                write(out);
            }
        } else {
            try (ObjectInputStream in = new ObjectInputStream(new FileInputStream(args[1]))) {
                read(in);
            }
        }
    }
}
