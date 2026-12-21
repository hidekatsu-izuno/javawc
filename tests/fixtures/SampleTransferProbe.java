import java.awt.image.*;
import java.util.Arrays;

public final class SampleTransferProbe {
    private static String text(Object data) {
        if (data instanceof byte[]) return Arrays.toString((byte[]) data);
        if (data instanceof short[]) return Arrays.toString((short[]) data);
        return Arrays.toString((int[]) data);
    }

    static void check(int type) {
        WritableRaster r = new BufferedImage(11, 3, type).getRaster();
        SampleModel m = r.getSampleModel();
        int n = m.getNumBands();
        int[] values = new int[n * 33];
        for (int i = 0; i < values.length; i++) values[i] = 129 + i * 217;
        r.setPixels(0, 0, 11, 3, values);
        DataBuffer src = r.getDataBuffer();
        System.out.println("type " + type + " " + m.hashCode());
        int[] order = n == 1 ? new int[]{0} : new int[]{n - 1, 0};
        SampleModel subset = m.createSubsetSampleModel(order);
        SampleModel first = m.createSubsetSampleModel(new int[]{0});
        System.out.println(subset.hashCode() + " " + first.hashCode() + " " + m.equals(subset)
                + " " + subset.equals(m.createSubsetSampleModel(order)) + " " + m.equals(null)
                + " " + m.equals(m.createCompatibleSampleModel(10, 3)));
        for (int i = 1; i <= 13; i++) {
            SampleModel other = new BufferedImage(11, 3, i).getSampleModel();
            if (m.equals(other)) System.out.println("equal " + i);
        }
        for (SampleModel model : new SampleModel[]{m, subset, first}) {
            DataBuffer dst = model.createDataBuffer();
            Object cell = model.getDataElements(8, 2, null, src);
            System.out.println(text(cell));
            if (cell != model.getDataElements(7, 1, cell, src)) throw new AssertionError();
            model.setDataElements(4, 2, cell, dst);
            System.out.println(text(model.getDataElements(4, 2, null, dst)));
            Object row = model.getDataElements(6, 0, 5, 2, null, src);
            System.out.println(text(row));
            model.setDataElements(1, 1, 5, 2, row, dst);
            if (row != model.getDataElements(1, 1, 5, 2, row, dst)) throw new AssertionError();
            System.out.println(text(row));
            model.setDataElements(0, 0, cell, src);
            System.out.println(Arrays.toString(r.getPixel(0, 0, (int[]) null)));
            try {
                model.getDataElements(11, 1, null, src);
                throw new AssertionError();
            } catch (ArrayIndexOutOfBoundsException expected) {}
            try {
                model.setDataElements(0, 0, "bad", dst);
                throw new AssertionError();
            } catch (ClassCastException expected) {}
            try {
                model.getDataElements(0, 0, 3, 2, cell, src);
                throw new AssertionError();
            } catch (ArrayIndexOutOfBoundsException expected) {}
        }
    }

    public static void main(String[] args) {
        for (int t = 1; t <= 13; t++) check(t);
    }
}
