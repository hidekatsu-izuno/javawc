import java.awt.image.*;
import java.util.Arrays;

public class ImageSampleModelProbe {
    public static void main(String[] args) {
        for (int type = 1; type <= 13; type++) {
            BufferedImage image = new BufferedImage(9, 7, type);
            SampleModel m = image.getSampleModel();
            SampleModel child = image.getSubimage(1, 2, 3, 4).getSampleModel();
            SampleModel moved = image.getRaster().createTranslatedChild(2, 3).getSampleModel();
            SampleModel copy = image.getData().getSampleModel();
            System.out.println(type + " " + m.getClass().getName() + " " + m.getWidth() + " " + m.getHeight()
                    + " " + m.getNumBands() + " " + m.getDataType() + " " + m.getTransferType()
                    + " " + m.getNumDataElements() + " " + Arrays.toString(m.getSampleSize())
                    + " " + m.getSampleSize(0));
            System.out.println((m == image.getRaster().getSampleModel()) + " " + (m == child)
                    + " " + (m == moved) + " " + (m == copy) + " " + child.getWidth());
            for (int band = -1; band <= m.getNumBands(); band++) {
                try {
                    System.out.println("bits " + band + " " + m.getSampleSize(band));
                } catch (RuntimeException e) {
                    System.out.println("bits " + band + " " + e.getClass().getName());
                }
            }
            if (m instanceof ComponentSampleModel) {
                ComponentSampleModel cm = (ComponentSampleModel)m;
                int[] offsets = cm.getBandOffsets();
                offsets[0] = -1;
                for (int band = -1; band <= m.getNumBands(); band++) {
                    try {
                        System.out.println("offset " + band + " " + cm.getOffset(-1, 3, band));
                    } catch (RuntimeException e) {
                        System.out.println("offset " + band + " " + e.getClass().getName());
                    }
                }
                System.out.println(cm.getPixelStride() + " " + cm.getScanlineStride()
                        + " " + Arrays.toString(cm.getBandOffsets()) + " " + Arrays.toString(cm.getBankIndices())
                        + " " + cm.getOffset(2, 3) + " " + cm.getOffset(2, 3, 0));
            } else if (m instanceof SinglePixelPackedSampleModel) {
                SinglePixelPackedSampleModel pm = (SinglePixelPackedSampleModel)m;
                System.out.println(pm.getScanlineStride() + " " + Arrays.toString(pm.getBitMasks())
                        + " " + Arrays.toString(pm.getBitOffsets()) + " " + pm.getOffset(2, 3));
            } else {
                MultiPixelPackedSampleModel pm = (MultiPixelPackedSampleModel)m;
                System.out.println(pm.getScanlineStride() + " " + pm.getPixelBitStride()
                        + " " + pm.getDataBitOffset() + " " + pm.getBitOffset(-1) + " " + pm.getOffset(-1, 3) + " " + pm.getOffset(2, 3));
            }
        }
    }
}
