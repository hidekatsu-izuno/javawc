import java.awt.image.*;
import java.util.Arrays;

public class DesktopBanksProbe {
    static final class CustomBuffer extends DataBuffer {
        final int[][] samples;
        CustomBuffer() {
            super(TYPE_INT, 2, 2, new int[]{1, 2});
            samples = new int[banks][size + 2];
            if (offset != 1 || dataType != TYPE_INT) throw new AssertionError();
        }
        public int getElem(int bank, int index) { return samples[bank][index + offsets[bank]]; }
        public void setElem(int bank, int index, int value) { samples[bank][index + offsets[bank]] = value; }
    }

    private static void samples(DataBuffer data) {
        System.out.println(data.getDataType() + " size " + data.getSize() + " banks " + data.getNumBanks()
                + " offset " + data.getOffset() + " " + Arrays.toString(data.getOffsets()));
        data.setElem(0, -1);
        data.setElem(1, 0, -2);
        data.setElemDouble(1, 1, 1234.75);
        data.setElemFloat(1, -12.5f);
        System.out.println(data.getElem(0) + " " + data.getElem(1, 0) + " " + data.getElemDouble(1, 1)
                + " " + data.getElemFloat(1) + " " + data.getElem(1));
        try { data.getElem(2, 0); throw new AssertionError(); }
        catch (ArrayIndexOutOfBoundsException expected) {}
        try { data.setElem(-50, 0); throw new AssertionError(); }
        catch (ArrayIndexOutOfBoundsException expected) {}
    }

    public static void main(String[] args) {
        byte[][] banks = {{0, 0, 0}, {0, 0, 0, 0}};
        int[] offsets = {1, 2};
        DataBufferByte bytes = new DataBufferByte(banks, 2, offsets);
        byte[] first = banks[0];
        banks[0] = null;
        offsets[0] = 0;
        bytes.getOffsets()[1] = 0;
        bytes.getBankData()[1] = null;
        samples(bytes);
        samples(new CustomBuffer());
        System.out.println((bytes.getData() == first) + " " + (bytes.getData(1) == banks[1]));
        System.out.println(Arrays.toString(first) + " " + Arrays.toString(bytes.getData(1)));
        samples(new DataBufferUShort(2, 2));
        samples(new DataBufferShort(new short[2][2], 2));
        samples(new DataBufferInt(2, 2));
        samples(new DataBufferFloat(2, 2));
        samples(new DataBufferDouble(new double[2][2], 2));
        int[] values = {3, 5, 7};
        DataBufferInt view = new DataBufferInt(values, 2, 1);
        view.setElem(1, 9);
        System.out.println(view.getElem(0) + " " + Arrays.toString(values));
        DataBufferDouble doubles = new DataBufferDouble(1);
        doubles.setElemDouble(0, 1.0 / 3);
        System.out.println(doubles.getElemDouble(0) + " " + doubles.getElemFloat(0));
        try { new DataBufferByte(-1); throw new AssertionError(); }
        catch (NegativeArraySizeException expected) {}
        try { new DataBufferInt(new int[2][2], 1, new int[1]); throw new AssertionError(); }
        catch (ArrayIndexOutOfBoundsException expected) {}
        try { new DataBufferUShort(new short[1][1], 2, new int[1]); throw new AssertionError(); }
        catch (IllegalArgumentException expected) {}
    }
}
