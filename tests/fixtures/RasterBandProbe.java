import java.awt.image.*;
import java.util.Arrays;

public class RasterBandProbe {
    private static void layout(SampleModel model) {
        System.out.println(model.getWidth() + "x" + model.getHeight() + " "
                + model.getNumBands() + " " + model.getNumDataElements() + " "
                + Arrays.toString(model.getSampleSize()) + " " + model.getSampleSize(0));
        if (model instanceof ComponentSampleModel) {
            ComponentSampleModel m = (ComponentSampleModel)model;
            System.out.println(Arrays.toString(m.getBandOffsets()) + " " + Arrays.toString(m.getBankIndices())
                    + " " + m.getOffset(1, 1) + " " + m.getOffset(1, 1, 0));
        }
        if (model instanceof SinglePixelPackedSampleModel) {
            SinglePixelPackedSampleModel m = (SinglePixelPackedSampleModel)model;
            System.out.println(Arrays.toString(m.getBitMasks()) + " " + Arrays.toString(m.getBitOffsets()));
        }
    }

    private static void check(int type) {
        BufferedImage image = new BufferedImage(4, 3, type);
        WritableRaster root = image.getRaster();
        System.out.println("type " + type);
        int n = root.getNumBands();
        int[] order = n == 1 ? new int[]{0} : new int[]{n - 1, 0};
        int[] values = new int[12 * n];
        for (int i = 0; i < values.length; i++) values[i] = i + 1;
        root.setPixels(0, 0, 4, 3, values);
        WritableRaster child = root.createWritableChild(1, 1, 2, 2, -1, 3, order);
        order[0] = 0;
        if (child.getDataBuffer() != root.getDataBuffer()) throw new AssertionError();
        layout(child.getSampleModel());
        System.out.println(child.getNumBands() + " " + child.getNumDataElements() + " "
                + Arrays.toString(child.getPixels(-1, 3, 2, 2, (int[]) null)));
        child.setPixel(-1, 3, new int[]{11, 23});
        System.out.println(Arrays.toString(root.getPixel(1, 1, (int[]) null)));
        WritableRaster nested = child.createWritableChild(-1, 3, 2, 2, 0, 0, new int[]{0});
        nested.setSample(1, 1, 0, 13);
        System.out.println(Arrays.toString(root.getPixel(2, 2, (int[]) null)));
        System.out.println(Arrays.toString(nested.getPixel(1, 1, (double[]) null)));
        Object data = child.getDataElements(-1, 3, 2, 2, null);
        if (data instanceof byte[]) System.out.println(Arrays.toString((byte[])data));
        if (data instanceof short[]) System.out.println(Arrays.toString((short[])data));
        if (data instanceof int[]) System.out.println(Arrays.toString((int[])data));
        WritableRaster copy = child.createCompatibleWritableRaster();
        copy.setDataElements(0, 0, 2, 2, data);
        System.out.println(Arrays.toString(copy.getPixels(0, 0, 2, 2, (int[])null)));
        layout(copy.getSampleModel());
        SampleModel sm = child.getSampleModel().createSubsetSampleModel(new int[]{0});
        layout(sm.createCompatibleSampleModel(2, 3));
        if (n > 1) {
            int[] reverse = new int[n];
            for (int i = 0; i < n; i++) reverse[i] = n - 1 - i;
            WritableRaster reversed = root.createWritableChild(0, 0, 4, 3, 0, 0, reverse);
            System.out.println(Arrays.toString(reversed.getPixel(1, 1, (int[]) null)));
            System.out.println(Arrays.toString(reversed.getPixels(0, 0, 2, 1, (float[]) null)));
            System.out.println(Arrays.toString(reversed.getSamples(0, 0, 2, 1, 0, (double[]) null)));
            WritableRaster clipped = reversed.createCompatibleWritableRaster();
            clipped.setRect(-1, -1, reversed);
            System.out.println(Arrays.toString(clipped.getPixels(0, 0, 2, 2, (int[]) null)));
            WritableRaster pair = root.createWritableChild(0, 0, 2, 2, 0, 0, new int[]{1, 0});
            WritableRaster target = pair.createCompatibleWritableRaster(3, 3);
            layout(target.getSampleModel());
            target.setRect(pair);
            System.out.println(Arrays.toString(target.getPixels(0, 0, 2, 2, (int[]) null)));
            try {
                child.createChild(-1, 3, 1, 1, 0, 0, new int[]{2});
                throw new AssertionError();
            } catch (ArrayIndexOutOfBoundsException expected) {}
        }
    }

    public static void main(String[] args) {
        for (int type = 1; type <= 13; type++) check(type);
    }
}
