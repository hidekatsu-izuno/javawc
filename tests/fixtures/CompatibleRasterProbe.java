import java.awt.image.*;
import java.util.Arrays;

public class CompatibleRasterProbe {
    static void show(SampleModel m) {
        System.out.println(m.getClass().getName() + " " + m.getWidth() + "x" + m.getHeight()
                + " " + m.getNumBands() + " " + m.getTransferType()
                + " " + Arrays.toString(m.getSampleSize()));
        if (m instanceof ComponentSampleModel) {
            ComponentSampleModel s = (ComponentSampleModel)m;
            System.out.println(Arrays.toString(s.getBandOffsets()) + " "
                    + s.getPixelStride() + " " + s.getScanlineStride() + " " + s.getOffset(1, 1));
        } else if (m instanceof SinglePixelPackedSampleModel) {
            System.out.println(Arrays.toString(((SinglePixelPackedSampleModel)m).getBitMasks()));
        } else {
            System.out.println(((MultiPixelPackedSampleModel)m).getScanlineStride());
        }
    }

    static void check(int kind) {
        BufferedImage image = new BufferedImage(3, 2, kind);
        ColorModel model = image.getColorModel();
        SampleModel sm = model.createCompatibleSampleModel(5, 4);
        WritableRaster r = model.createCompatibleWritableRaster(5, 4);
        System.out.println(kind + " " + model.isCompatibleSampleModel(sm)
                + " " + model.isCompatibleRaster(r));
        DataBuffer standalone = sm.createDataBuffer();
        int end = standalone.getSize() - 1;
        standalone.setElem(end, 99);
        System.out.println(standalone.getClass().getName() + " " + standalone.getSize() + " "
                + standalone.getElem(end) + " " + sm.createDataBuffer().getElem(end));
        System.out.println(sm.createSubsetSampleModel(new int[]{0}).createDataBuffer().getSize());
        show(sm);
        show(r.getSampleModel());
        DataBuffer data = r.getDataBuffer();
        if (data == image.getRaster().getDataBuffer() || r.getParent() != null) throw new AssertionError();
        r.setPixel(0, 0, new int[]{13, 23, 31, 41});
        System.out.println(data.getSize() + " " + data.getElem(0) + " " + data.getElem(1));
        data.setElem(0, 117);
        System.out.println(Arrays.toString(r.getPixel(0, 0, (int[])null)));
        WritableRaster alpha = model.getAlphaRaster(r);
        if (alpha != null) {
            alpha.setSample(0, 0, 0, 84);
            System.out.println(Arrays.toString(r.getPixel(0, 0, (int[])null)));
        }
        try {
            model.createCompatibleSampleModel(0, 2);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
        try {
            model.createCompatibleSampleModel(Integer.MAX_VALUE, Integer.MAX_VALUE);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
        try {
            model.createCompatibleWritableRaster(2, -1);
            throw new AssertionError();
        } catch (RuntimeException expected) { System.out.println(expected.getClass().getName()); }
    }

    public static void main(String[] args) {
        for (int type = 1; type <= 13; type++) check(type);
    }
}
