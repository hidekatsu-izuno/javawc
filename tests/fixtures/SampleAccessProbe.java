import java.awt.image.*;
import java.util.Arrays;

public final class SampleAccessProbe {
    private static void check(int type) {
        BufferedImage image = new BufferedImage(11, 4, type);
        WritableRaster raster = image.getRaster();
        SampleModel sm = raster.getSampleModel();
        DataBuffer live = raster.getDataBuffer();
        int n = sm.getNumBands();
        int[] input = new int[44 * n];
        for (int i = 0; i < input.length; i++) input[i] = 3 + 19 * i;
        sm.setPixels(0, 0, 11, 4, input, live);
        System.out.println("type " + type);
        System.out.println(Arrays.toString(raster.getPixels(6, 1, 5, 2, (int[])null)));
        System.out.println(Arrays.toString(sm.getPixels(6, 1, 5, 2, (int[])null, live)));
        sm.setSample(8, 2, 0, -7, live);
        sm.setSample(7, 2, n - 1, 48.75f, live);
        sm.setSample(6, 2, 0, 249.125, live);
        System.out.println(sm.getSample(8, 2, 0, live) + " " + sm.getSampleFloat(7, 2, n - 1, live)
                + " " + sm.getSampleDouble(6, 2, 0, live));
        System.out.println(Arrays.toString(sm.getSamples(5, 2, 6, 1, 0, (int[])null, live)));
        System.out.println(Arrays.toString(sm.getSamples(5, 2, 6, 1, n - 1, (float[])null, live)));
        System.out.println(Arrays.toString(sm.getSamples(5, 2, 6, 1, 0, (double[])null, live)));

        DataBuffer detached = sm.createDataBuffer();
        sm.setPixel(1, 2, sm.getPixel(7, 2, (int[])null, live), detached);
        sm.setPixel(2, 2, sm.getPixel(8, 2, (float[])null, live), detached);
        sm.setPixel(3, 2, sm.getPixel(6, 2, (double[])null, live), detached);
        sm.setPixels(6, 0, 3, 1, sm.getPixels(1, 2, 3, 1, (float[])null, detached), detached);
        sm.setPixels(6, 1, 3, 1, sm.getPixels(1, 2, 3, 1, (double[])null, detached), detached);
        sm.setSamples(6, 0, 2, 1, 0, new int[]{7, 8}, detached);
        sm.setSamples(6, 1, 2, 1, 0, new float[]{10.75f, 11.75f}, detached);
        sm.setSamples(6, 2, 2, 1, n - 1, new double[]{14.5, 15.5}, detached);
        int[] out = new int[9 * n + 1];
        out[out.length - 1] = -1;
        if (sm.getPixels(6, 0, 3, 3, out, detached) != out) throw new AssertionError();
        System.out.println(Arrays.toString(out));

        if (n > 1) {
            SampleModel subset = sm.createSubsetSampleModel(new int[]{n - 1, 0});
            subset.setPixel(4, 1, new int[]{11, 27}, live);
            System.out.println(Arrays.toString(raster.getPixel(4, 1, (int[])null)));
            System.out.println(Arrays.toString(subset.getPixel(4, 1, (int[])null, live)));
            try {
                subset.setPixel(4, 1, new int[]{19}, live);
                throw new AssertionError();
            } catch (ArrayIndexOutOfBoundsException expected) {}
            System.out.println(Arrays.toString(raster.getPixel(4, 1, (int[])null)));
        }
        try {
            sm.getSample(0, 0, n, live);
            throw new AssertionError();
        } catch (ArrayIndexOutOfBoundsException expected) {}
        try {
            sm.getPixels(10, 3, 2, 2, (int[])null, live);
            throw new AssertionError();
        } catch (ArrayIndexOutOfBoundsException expected) {}
    }

    public static void main(String[] args) {
        for (int i = 1; i <= 13; i++) check(i);
        SampleModel sm = new BufferedImage(3, 2, BufferedImage.TYPE_BYTE_GRAY).getSampleModel();
        DataBufferDouble numbers = new DataBufferDouble(new double[9], 6, 3);
        sm.setSample(1, 0, 0, 3.125, numbers);
        System.out.println(numbers.getData()[4] + " " + sm.getSampleFloat(1, 0, 0, numbers));
    }
}
