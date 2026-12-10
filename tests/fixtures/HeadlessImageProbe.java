import java.awt.Image;
import java.awt.image.BufferedImage;
import java.awt.image.RenderedImage;
import java.awt.image.WritableRenderedImage;
import java.util.Arrays;

public class HeadlessImageProbe {
    private static final int[] COLOR = {0x8080f1ff, 0x017fff00, 0x00112233, 0xfe001080};

    private static void pixels(int type) {
        BufferedImage image = new BufferedImage(2, 2, type);
        System.out.println("type=" + type + ":" + image.getType() + ":" + image.getTransparency() + ":" + image.isAlphaPremultiplied()
                + ":" + image.getWidth() + ":" + image.getHeight() + ":" + image.getRGB(0, 0));
        image.setRGB(0, 0, COLOR[0]);
        image.setRGB(1, 0, COLOR[1]);
        image.setRGB(0, 1, COLOR[2]);
        image.setRGB(1, 1, COLOR[3]);
        System.out.println("scalar=" + Arrays.toString(new int[]{
                image.getRGB(0, 0), image.getRGB(1, 0), image.getRGB(0, 1), image.getRGB(1, 1)}));
        int[] bulk = image.getRGB(0, 0, 2, 2, null, 1, 3);
        System.out.println("bulk=" + Arrays.toString(bulk));
        Image view = image;
        RenderedImage rendered = image;
        System.out.println("views=" + view.getWidth(null) + ":" + view.getHeight(null) + ":"
                + (view instanceof WritableRenderedImage) + ":" + rendered.getMinX() + ":" + rendered.getMinY());
    }

    private static void channels(int type) {
        BufferedImage pixel = new BufferedImage(1, 1, type);
        int hash = 0;
        for (int alpha = 0; alpha <= 255; alpha += 5) {
            for (int component = 0; component <= 255; component++) {
                pixel.setRGB(0, 0, (alpha << 24) | (component << 16)
                        | ((255 - component) << 8) | (193 * component & 255));
                hash = 31 * hash + pixel.getRGB(0, 0);
            }
        }
        System.out.println("channels=" + type + ":" + hash);
    }

    private static void fail(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + "=none");
        } catch (RuntimeException error) {
            System.out.println(label + "=" + error.getClass().getSimpleName() + ":" + error.getMessage());
        }
    }

    public static void main(String[] args) {
        for (int type : new int[]{BufferedImage.TYPE_INT_RGB, BufferedImage.TYPE_INT_ARGB,
                BufferedImage.TYPE_INT_ARGB_PRE, BufferedImage.TYPE_INT_BGR,
                BufferedImage.TYPE_3BYTE_BGR, BufferedImage.TYPE_4BYTE_ABGR, BufferedImage.TYPE_4BYTE_ABGR_PRE,
                BufferedImage.TYPE_USHORT_565_RGB, BufferedImage.TYPE_USHORT_555_RGB,
                BufferedImage.TYPE_BYTE_GRAY, BufferedImage.TYPE_USHORT_GRAY,
                BufferedImage.TYPE_BYTE_BINARY, BufferedImage.TYPE_BYTE_INDEXED}) {
            pixels(type);
        }

        channels(BufferedImage.TYPE_INT_ARGB_PRE);
        channels(BufferedImage.TYPE_4BYTE_ABGR_PRE);
        channels(BufferedImage.TYPE_USHORT_565_RGB);
        channels(BufferedImage.TYPE_USHORT_555_RGB);
        channels(BufferedImage.TYPE_BYTE_GRAY);
        channels(BufferedImage.TYPE_USHORT_GRAY);
        channels(BufferedImage.TYPE_BYTE_BINARY);
        channels(BufferedImage.TYPE_BYTE_INDEXED);

        BufferedImage image = new BufferedImage(2, 2, BufferedImage.TYPE_INT_ARGB);
        image.setRGB(0, 0, 2, 2, COLOR, 2, -2);
        int[] buffer = new int[4];
        System.out.println("stride=" + (image.getRGB(0, 0, 2, 2, buffer, 0, 2) == buffer)
                + ":" + Arrays.toString(buffer));
        fail("width", () -> new BufferedImage(0, 3, BufferedImage.TYPE_INT_ARGB));
        fail("unknown", () -> new BufferedImage(1, 1, 999));
        fail("bounds", () -> image.getRGB(2, 0));
        fail("write-bounds", () -> image.setRGB(0, -1, 0));
    }
}
