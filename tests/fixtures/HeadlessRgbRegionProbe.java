import java.awt.image.BufferedImage;
import java.util.Arrays;

public final class HeadlessRgbRegionProbe {
    private static void check(int type) {
        BufferedImage image = new BufferedImage(4, 3, type);
        BufferedImage view = image.getSubimage(1, 1, 2, 2);
        int[] colors = {0x00112233, 0x801234ab, 0xfe803020, 0x012c3c4c};
        view.setRGB(0, 0, 2, 2, colors, 2, -2);
        int[] output = new int[8];
        int[] result = view.getRGB(0, 0, 2, 2, output, 4, -3);
        System.out.println(type + " " + (result == output) + " " + Arrays.toString(output));
        System.out.println(Arrays.toString(image.getRGB(1, 1, 2, 2, null, 0, 2)));

        try {
            view.setRGB(0, 0, 2, 1, new int[] {0x01020304}, 0, 2);
            throw new AssertionError("setRGB accepted a short array");
        } catch (ArrayIndexOutOfBoundsException expected) {
            System.out.println("partial write " + Integer.toHexString(image.getRGB(1, 1))
                    + " " + Integer.toHexString(image.getRGB(2, 1)));
        }
        int[] shortOutput = new int[1];
        try {
            view.getRGB(0, 0, 2, 1, shortOutput, 0, 2);
            throw new AssertionError("getRGB accepted a short array");
        } catch (ArrayIndexOutOfBoundsException expected) {
            System.out.println("partial read " + Integer.toHexString(shortOutput[0]));
        }

        System.out.println("empty " + (view.getRGB(0, 0, 0, 0, output, 0, 0) == output));
    }

    public static void main(String[] args) {
        check(BufferedImage.TYPE_INT_RGB);
        check(BufferedImage.TYPE_INT_ARGB);
    }
}
