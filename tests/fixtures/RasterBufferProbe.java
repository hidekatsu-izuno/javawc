import java.awt.image.*;
import java.util.Arrays;

public final class RasterBufferProbe {
    private static int[] contents(DataBuffer data) {
        int[] values = new int[data.getSize()];
        for (int i = 0; i < values.length; i++) values[i] = data.getElem(0, i);
        return values;
    }

    private static void edges(WritableRaster child) {
        String result = "";
        for (int i = 0; i < 12; i++) {
            try {
                switch (i) {
                    case 0: child.getPixels(-5, 7, 1, 1, (int[])null); break;
                    case 1: child.getPixels(-5, 7, 1, 1, (float[])null); break;
                    case 2: child.getPixels(-5, 7, 1, 1, (double[])null); break;
                    case 3: child.getSamples(-5, 7, 1, 1, 0, (int[])null); break;
                    case 4: child.getSamples(-5, 7, 1, 1, 0, (float[])null); break;
                    case 5: child.getSamples(-5, 7, 1, 1, 0, (double[])null); break;
                    case 6: child.setPixels(-5, 7, 1, 1, new int[4]); break;
                    case 7: child.setPixels(-5, 7, 1, 1, new float[4]); break;
                    case 8: child.setPixels(-5, 7, 1, 1, new double[4]); break;
                    case 9: child.setSamples(-5, 7, 1, 1, 0, new int[]{1}); break;
                    case 10: child.setSamples(-5, 7, 1, 1, 0, new float[]{1}); break;
                    case 11: child.setSamples(-5, 7, 1, 1, 0, new double[]{1}); break;
                }
                result += "Y";
            } catch (ArrayIndexOutOfBoundsException expected) {
                result += "-";
            }
        }
        System.out.println(result);
    }

    private static void check(BufferedImage image) {
        WritableRaster raster = image.getRaster();
        WritableRaster child = image.getSubimage(1, 1, 3, 2).getRaster().createWritableTranslatedChild(-4, 7);
        DataBuffer data = child.getDataBuffer();
        System.out.println(image.getType() + " " + data.getClass().getName() + " " + data.getDataType()
                + " " + data.getSize() + " " + Arrays.toString(data.getOffsets()));
        if (data != raster.getDataBuffer() || data != image.getTile(0, 0).getDataBuffer()
                || data != child.getDataBuffer() || data.getNumBanks() != 1) throw new AssertionError();

        for (int i = 0; i < data.getSize(); i++) data.setElem(i, 0x89abcdef + 137 * i);
        System.out.println(Arrays.toString(contents(data)));
        System.out.println(Arrays.toString(child.getPixels(-4, 7, 3, 2, (int[])null)));
        int bands = child.getNumBands();
        int[] values = new int[6 * bands];
        for (int i = 0; i < values.length; i++) values[i] = 7 * i + 1;
        child.setPixels(-4, 7, 3, 2, values);
        System.out.println(Arrays.toString(contents(data)));
        System.out.println(Arrays.toString(raster.getSamples(1, 1, 3, 2, bands - 1, (int[])null)));

        child.setSamples(-4, 7, 2, 1, 0, new double[]{2.75, 3.25});
        child.setSamples(-4, 8, 2, 1, 0, new float[]{4.5f, 5.75f});
        child.setSamples(-2, 7, 1, 2, 0, new int[]{6, 7});
        float[] out = new float[6 * bands + 1];
        out[out.length - 1] = -1;
        if (child.getPixels(-4, 7, 3, 2, out) != out) throw new AssertionError();
        System.out.println(Arrays.toString(out));
        child.setPixels(-4, 7, 3, 2, out);
        double[] doubles = child.getPixels(-4, 7, 3, 2, (double[])null);
        child.setPixels(-4, 7, 3, 2, doubles);
        System.out.println(Arrays.toString(child.getSamples(-4, 7, 3, 2, 0, (double[])null)));
        System.out.println(Arrays.toString(child.getSamples(-4, 7, 3, 2, 0, (float[])null)));
        Object region = child.getDataElements(-4, 7, 3, 2, null);
        if (region instanceof byte[]) System.out.println(Arrays.toString((byte[])region));
        if (region instanceof short[]) System.out.println(Arrays.toString((short[])region));
        if (region instanceof int[]) System.out.println(Arrays.toString((int[])region));
        WritableRaster dest = new BufferedImage(4, 3, image.getType()).getRaster();
        dest.setDataElements(1, 1, 3, 2, region);
        if (!Arrays.equals(child.getPixels(-4, 7, 3, 2, (int[])null),
                dest.getPixels(1, 1, 3, 2, (int[])null))) throw new AssertionError();
        if (dest.getDataElements(1, 1, 3, 2, region) != region) throw new AssertionError();
        edges(child);
        DataBuffer copy = image.getData().getDataBuffer();
        if (copy == data) throw new AssertionError();
        int original = copy.getElem(0);
        data.setElem(0, 0, 0);
        if (original != copy.getElem(0)) throw new AssertionError();
        if (data instanceof DataBufferInt) {
            DataBufferInt ints = (DataBufferInt)data;
            int[] pixels = ints.getData();
            if (ints.getBankData()[0] != pixels || pixels != ints.getData(0)) throw new AssertionError();
            pixels[0] = 0xff123456;
            System.out.println(Integer.toHexString(image.getRGB(0, 0)));
            image.setRGB(1, 0, 0xff56789a);
            System.out.println(Integer.toHexString(pixels[1]));
        }
        // A returned bank must always be live. The packed runtime can
        // explicitly decline native byte[] and short[] access.
        try {
            if (data instanceof DataBufferByte) {
                byte[] raw = ((DataBufferByte)data).getData(0);
                raw[0] = 47;
                if (data.getElem(0) != 47) throw new AssertionError();
            }
            if (data instanceof DataBufferUShort) {
                short[] raw = ((DataBufferUShort)data).getBankData()[0];
                raw[0] = 1234;
                if (data.getElem(0) != 1234) throw new AssertionError();
            }
        } catch (UnsupportedOperationException expected) {
            data.setElem(0, 47);
            if (data.getElem(0) != 47) throw new AssertionError();
        }
        try { data.getElem(data.getSize()); throw new AssertionError(); }
        catch (ArrayIndexOutOfBoundsException expected) {}
        try { data.setElem(-1, 42); throw new AssertionError(); }
        catch (ArrayIndexOutOfBoundsException expected) {}
        try { child.getPixels(-6, 7, 2, 1, (int[])null); throw new AssertionError(); }
        catch (ArrayIndexOutOfBoundsException expected) {}
        try { child.getSamples(-4, 7, 3, 2, 0, new int[2]); throw new AssertionError(); }
        catch (ArrayIndexOutOfBoundsException expected) {}
    }

    public static void main(String[] args) {
        for (int kind = BufferedImage.TYPE_INT_RGB; kind <= BufferedImage.TYPE_BYTE_INDEXED; kind++)
            check(new BufferedImage(9, 3, kind));
    }
}
