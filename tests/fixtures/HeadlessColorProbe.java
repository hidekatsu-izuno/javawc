import java.awt.Color;
import java.awt.color.ColorSpace;
import java.util.Arrays;

public final class HeadlessColorProbe {
    private static final class Overridden extends Color {
        Overridden() { super(15, 16, 17, 0); }
        @Override public int getRGB() { return 0x12203040; }
        @Override public int getRed() { return 23; }
    }

    private static void failure(Runnable action) {
        try {
            action.run();
            System.out.println("ok");
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName() + ":" + e.getMessage());
        }
    }

    private static void print(Color color) {
        System.out.println(color + ":" + Integer.toHexString(color.getRGB()) + ":" + color.hashCode()
                + ":" + color.getTransparency() + ":" + Arrays.toString(color.getRGBComponents(null))
                + ":" + Arrays.toString(color.getColorComponents(null))
                + ":" + (color.getColorSpace() == ColorSpace.getInstance(ColorSpace.CS_sRGB)));
        System.out.println(color.brighter() + ":" + color.darker()
                + ":" + color.brighter().getAlpha() + ":" + color.darker().getAlpha());
    }

    public static void main(String[] args) {
        Color[] lower = {Color.white, Color.lightGray, Color.gray, Color.darkGray, Color.black, Color.red,
                Color.pink, Color.orange, Color.yellow, Color.green, Color.magenta, Color.cyan, Color.blue};
        Color[] upper = {Color.WHITE, Color.LIGHT_GRAY, Color.GRAY, Color.DARK_GRAY, Color.BLACK, Color.RED,
                Color.PINK, Color.ORANGE, Color.YELLOW, Color.GREEN, Color.MAGENTA, Color.CYAN, Color.BLUE};
        for (int i = 0; i < lower.length; i++) {
            Color color = lower[i];
            System.out.println((color == upper[i]) + ":" + Integer.toHexString(color.getRGB()));
        }
        print(Color.BLACK);
        print(new Color(0, 2, 1, 0));
        print(new Color(0x01123456));
        print(new Color(0x80123456, true));
        print(new Color(0x00123456, false));
        print(new Color(0.1f, 0.25f, 0.5f));
        print(new Color(-0.001f, 0.25f, 0.5f, 0.25f));
        print(new Overridden());
        print(Color.decode("#047da0"));
        System.out.println(new Color(0x12203040, true).equals(new Overridden()) + ":" + Color.RED.equals(null));
        float[] dest = {9f, 9f, 9f, 9f, 9f};
        System.out.println((Color.PINK.getRGBComponents(dest) == dest) + ":" + Arrays.toString(dest));
        failure(() -> Color.GREEN.getRGBColorComponents(new float[0]));
        failure(() -> new Color(-1, 256, 0, -1));
        failure(() -> new Color(-0.001f, 0.25f, 0.5f));
        failure(() -> new Color(0.5f, 1.001f, 0.5f, 0.5f));
        failure(() -> new Color(0.5f, 2f, 0.5f));
        failure(() -> Color.decode("not a color"));
    }
}
