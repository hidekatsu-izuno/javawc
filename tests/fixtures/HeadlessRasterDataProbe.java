import java.awt.image.BufferedImage;
import java.awt.image.WritableRaster;
import java.util.Arrays;

public final class HeadlessRasterDataProbe {
    private static String text(Object value) {
        if (value instanceof int[]) return Arrays.toString((int[]) value);
        if (value instanceof short[]) return Arrays.toString((short[]) value);
        return Arrays.toString((byte[]) value);
    }

    private static void failure(String label, boolean message, Runnable operation) {
        try {
            operation.run();
            System.out.println(label + ":ok");
        } catch (RuntimeException e) {
            System.out.println(label + ":" + e.getClass().getName() + (message ? ":" + e.getMessage() : ""));
        }
    }

    public static void main(String[] args) {
        for (int kind = BufferedImage.TYPE_INT_RGB; kind <= BufferedImage.TYPE_BYTE_INDEXED; kind++) {
            BufferedImage image = new BufferedImage(3, 2, kind);
            WritableRaster raster = image.getRaster();
            image.setRGB(1, 1, 0x80123456);
            Object data = raster.getDataElements(1, 1, null);
            BufferedImage sub = image.getSubimage(1, 0, 2, 2);
            boolean reused = sub.getRaster().getDataElements(0, 1, data) == data;
            System.out.println(kind + ":" + data.getClass().getName() + ":" + text(data) + ":" + reused);

            Object empty;
            if (data instanceof int[]) {
                ((int[]) data)[0] = 0xff707172;
                empty = new int[0];
            } else if (data instanceof short[]) {
                ((short[]) data)[0] = (short) 0x8765;
                empty = new short[0];
            } else {
                Arrays.fill((byte[]) data, (byte) 0xa6);
                empty = new byte[0];
            }
            sub.getRaster().setDataElements(0, 1, data);
            System.out.println(text(raster.getDataElements(1, 1, null)) + ":" + Integer.toHexString(image.getRGB(1, 1)));

            failure("wrong-type", false, () -> raster.getDataElements(0, 0, "bad"));
            failure("write-null", true, () -> raster.setDataElements(0, 0, (Object) null));
            failure("read-coordinate", true, () -> raster.getDataElements(-1, 0, null));
            failure("write-coordinate", true, () -> raster.setDataElements(-1, 0, (Object) null));
            failure("short-read", true, () -> raster.getDataElements(1, 1, empty));
            failure("short-write", true, () -> raster.setDataElements(1, 1, empty));
            if (data instanceof byte[] && ((byte[]) data).length > 1) {
                byte[] one = {(byte) -33};
                failure("partial-write", true, () -> raster.setDataElements(1, 1, one));
                failure("partial-read", true, () -> raster.getDataElements(1, 1, one));
                System.out.println(text(raster.getDataElements(1, 1, null)) + ":" + text(one));
            }
        }
    }
}
