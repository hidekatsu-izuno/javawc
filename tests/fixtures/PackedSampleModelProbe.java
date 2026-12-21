import java.awt.image.*;
import java.util.Arrays;

public class PackedSampleModelProbe {
    static void describe(SampleModel model) {
        System.out.println(model.getDataType()+" "+model.getTransferType()+" "+model.getNumBands()
            +" "+model.getNumDataElements()+" "+model.getWidth()+"x"+model.getHeight()
            +" "+model.getSampleSize(0)+" "+Arrays.toString(model.getSampleSize())
            +" "+model.hashCode()+" "+model.createDataBuffer().getSize());
        if (model instanceof SinglePixelPackedSampleModel) {
            SinglePixelPackedSampleModel m = (SinglePixelPackedSampleModel) model;
            System.out.println(m.getScanlineStride()+" "+m.getOffset(2,1)+" "
                +Arrays.toString(m.getBitMasks())+" "+Arrays.toString(m.getBitOffsets()));
        } else {
            MultiPixelPackedSampleModel m = (MultiPixelPackedSampleModel) model;
            System.out.println(m.getScanlineStride()+" "+m.getOffset(2,1)+" "
                +m.getPixelBitStride()+" "+m.getBitOffset(2)+" "+m.getDataBitOffset());
        }
    }

    static void transfer(SampleModel m) {
        DataBuffer b = m.createDataBuffer();
        int[] data = new int[10*m.getNumBands()];
        for (int i=0; i<data.length; i++) data[i] = 3+i*53;
        m.setPixels(0,0,5,2,data,b);
        System.out.println(Arrays.toString(m.getPixels(0,0,5,2,(int[])null,b)));
        Object row = m.getDataElements(0,1,5,1,null,b);
        System.out.println(Arrays.deepToString(new Object[]{row}));
        m.setDataElements(0,0,5,1,row,b);
        Object first = m.getDataElements(0,0,null,b);
        System.out.println(first==m.getDataElements(1,0,first,b));
        m.setSample(3,1,0,255,b);
        System.out.println(Arrays.toString(m.getPixel(3,1,(int[])null,b)));
        int[] raw = new int[b.getSize()];
        for (int i=0; i<raw.length; i++) raw[i]=b.getElem(i);
        System.out.println(Arrays.toString(raw));
        try { m.getSample(0,0,m.getNumBands(),b); }
        catch (ArrayIndexOutOfBoundsException e) { System.out.println("band"); }
    }

    static void single(int type, int[] masks) {
        SinglePixelPackedSampleModel m = new SinglePixelPackedSampleModel(type,5,2,8,masks);
        masks[0]=0;
        m.getBitMasks()[0]=0;
        m.getBitOffsets()[0]=0;
        m.getSampleSize()[0]=0;
        describe(m);
        transfer(m);
        SampleModel sub = m.createSubsetSampleModel(new int[]{1,0});
        describe(sub);
        describe(sub.createSubsetSampleModel(new int[]{1}));
        describe(m.createCompatibleSampleModel(3,4));
        System.out.println(m.equals(new SinglePixelPackedSampleModel(type,5,2,8,m.getBitMasks())));
        System.out.println(m.equals(new SinglePixelPackedSampleModel(type,5,2,m.getBitMasks())));
    }

    static void multi(int type, int bits, int offset) {
        MultiPixelPackedSampleModel m = new MultiPixelPackedSampleModel(type,5,2,bits,7,offset);
        describe(m);
        transfer(m);
        describe(m.createSubsetSampleModel(null));
        describe(m.createCompatibleSampleModel(7,3));
        System.out.println(m.equals(new MultiPixelPackedSampleModel(type,5,2,bits,7,offset)));
        System.out.println(m.equals(new MultiPixelPackedSampleModel(type,5,2,bits,7,offset+1)));
    }

    public static void main(String[] args) {
        single(0,new int[]{0x1f0,15,0});
        single(1,new int[]{0xf800,0x7e0,31});
        single(3,new int[]{0xff000000,0xff0000,0xff00,0xff});
        single(3,new int[]{-1,0});
        multi(0,1,3);
        multi(0,4,12);
        multi(1,2,20);
        multi(1,16,16);
        multi(3,8,40);
        multi(3,16,16);
        multi(3,32,0);
        try { new SinglePixelPackedSampleModel(0,5,2,new int[]{5}); }
        catch (IllegalArgumentException e) { System.out.println("mask"); }
        try { new SinglePixelPackedSampleModel(0,5,2,new int[0]); }
        catch (IllegalArgumentException e) { System.out.println("empty"); }
        try { new MultiPixelPackedSampleModel(0,5,2,3); }
        catch (RasterFormatException e) { System.out.println("bits"); }
        try { new MultiPixelPackedSampleModel(0,5,2,0); }
        catch (ArithmeticException e) { System.out.println("zero"); }
        try { new MultiPixelPackedSampleModel(2,5,2,2); }
        catch (IllegalArgumentException e) { System.out.println("type"); }
        try { new MultiPixelPackedSampleModel(0,5,2,1).createSubsetSampleModel(new int[2]); }
        catch (RasterFormatException e) { System.out.println("subset"); }
        for (int type : new int[]{BufferedImage.TYPE_BYTE_BINARY,BufferedImage.TYPE_USHORT_565_RGB,BufferedImage.TYPE_INT_RGB}) {
            SampleModel model = new BufferedImage(5,2,type).getSampleModel();
            describe(model);
            transfer(model);
        }
    }
}
