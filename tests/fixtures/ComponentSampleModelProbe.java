import java.awt.image.*;
import java.util.Arrays;

public class ComponentSampleModelProbe {
    static void describe(SampleModel m) {
        BandedSampleModelProbe.describe(m);
    }

    static void compatible(int pixel, int line, int span) {
        SampleModel m = new ComponentSampleModel(0, 2, 2, pixel, line, new int[]{span+1, 1, 2});
        describe(m.createCompatibleSampleModel(4, 3));
    }

    public static void main(String[] args) {
        Object[] values = {
            new byte[]{1,-1,2,-2}, new short[]{-1,2,300,-400}, new short[]{-1,2,300,-400},
            new int[]{-100000,200000,300000,400000}, new float[]{1.5f,2.25f,3.125f,-4.5f},
            new double[]{1.5,2.25,3.125,-4.5}
        };
        for (int t=0; t<=5; t++) {
            int[] banks = {2, 0};
            int[] offsets = {3, 1};
            ComponentSampleModel m = new ComponentSampleModel(t, 3, 2, 2, 9, banks, offsets);
            banks[0] = offsets[0] = 0;
            m.getBankIndices()[0] = m.getBandOffsets()[0] = 0;
            describe(m);
            DataBuffer b = m.createDataBuffer();
            m.setPixel(2, 1, new double[]{12.25, -3.75}, b);
            System.out.println(Arrays.toString(m.getPixel(2,1,(double[])null,b))+" "+b.getElemDouble(2,16));
            m.setSample(1,1,0,35.5f,b);
            System.out.println(m.getSampleFloat(1,1,0,b)+" "+m.getSampleDouble(1,1,0,b));
            BandedSampleModelProbe.transfer(m, b, values[t]);
            SampleModel sub = m.createSubsetSampleModel(new int[]{1,0});
            describe(sub);
            System.out.println(Arrays.toString(sub.getPixel(2,1,(double[])null,b)));
            System.out.println(m.equals(sub)+" "+m.equals(sub.createSubsetSampleModel(new int[]{1,0})));
            describe(m.createCompatibleSampleModel(4,3));
        }
        compatible(8,4,2);
        compatible(8,2,4);
        compatible(4,2,8);
        compatible(4,8,2);
        compatible(2,8,4);
        compatible(2,4,8);
        PixelInterleavedSampleModel p = new PixelInterleavedSampleModel(0,3,2,4,14,new int[]{5,4,3});
        describe(p);
        describe(p.createSubsetSampleModel(new int[]{2,0}));
        describe(p.createCompatibleSampleModel(5,3));
        DataBuffer buf = p.createDataBuffer();
        p.setPixel(2,1,new int[]{14,15,16},buf);
        System.out.println(buf.getElem(27)+" "+buf.getElem(26)+" "+buf.getElem(25));
        RenderedImage image = new BufferedImage(3,2,BufferedImage.TYPE_3BYTE_BGR);
        System.out.println((image.getSources()==null)+" "+(image.getPropertyNames()==null)+" "+(image.getProperty("missing")!=null));
        describe(image.getSampleModel());
        try { new ComponentSampleModel(6,2,2,1,3,new int[]{0}); } catch (IllegalArgumentException e) { System.out.println("type"); }
        try { new ComponentSampleModel(0,2,2,1,3,new int[]{-1},new int[]{0}); } catch (IllegalArgumentException e) { System.out.println("bank"); }
        try { new ComponentSampleModel(0,2,2,1,3,new int[]{Integer.MAX_VALUE}); } catch (IllegalArgumentException e) { System.out.println("size"); }
        try { new PixelInterleavedSampleModel(0,2,2,2,3,new int[]{0,1}); } catch (IllegalArgumentException e) { System.out.println("line"); }
        try { new PixelInterleavedSampleModel(0,2,2,2,5,new int[]{0,3}); } catch (IllegalArgumentException e) { System.out.println("pixel"); }
        try { p.createSubsetSampleModel(new int[]{3}); } catch (ArrayIndexOutOfBoundsException e) { System.out.println("index"); }
    }
}
