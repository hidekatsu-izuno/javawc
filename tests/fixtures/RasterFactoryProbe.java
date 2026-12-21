import java.awt.Point;
import java.awt.Rectangle;
import java.awt.image.*;
import java.util.Arrays;

public class RasterFactoryProbe {
    // Reverse the storage order to distinguish callbacks from direct array reads.
    static class Reverse extends SampleModel {
        void verifyFields() {
            System.out.println(width+" "+height+" "+dataType+" "+numBands);
            width = 7;
            height = 3;
            dataType = DataBuffer.TYPE_USHORT;
            numBands = 2;
            System.out.println(getWidth()+" "+getHeight()+" "+getDataType()+" "+getNumBands());
        }
        Reverse(int w, int h) { super(DataBuffer.TYPE_INT,w,h,1); }
        public int getNumDataElements() { return 1; }
        public int getSample(int x,int y,int i,DataBuffer b) {
            return b.getElem(getWidth()*(y+1)-1-x);
        }
        public void setSample(int x,int y,int i,int v,DataBuffer b) {
            b.setElem(getWidth()*(y+1)-1-x,v);
        }
        public Object getDataElements(int x,int y,Object a,DataBuffer b) {
            int[] dst = a==null ? new int[1] : (int[])a;
            dst[0]=getSample(x,y,0,b);
            return dst;
        }
        public void setDataElements(int x,int y,Object a,DataBuffer b) {
            setSample(x,y,0,((int[])a)[0],b);
        }
        public int getSampleSize(int i) { return 32; }
        public int[] getSampleSize() { return new int[]{32}; }
        public SampleModel createCompatibleSampleModel(int w,int h) { return new Reverse(w,h); }
        public SampleModel createSubsetSampleModel(int[] bands) { return this; }
        public DataBuffer createDataBuffer() { return new DataBufferInt(getWidth()*getHeight()); }
    }
    static class Layout extends ComponentSampleModel {
        Layout() { super(DataBuffer.TYPE_BYTE, 3, 2, 2, 8, new int[]{0,1}, new int[]{1,0}); }
        void verifyFields() {
            System.out.println(width+" "+height+" "+dataType+" "+numBands+" "+numBanks
                +" "+pixelStride+" "+scanlineStride+" "+Arrays.toString(bankIndices)
                +" "+Arrays.toString(bandOffsets));
            bankIndices[0] = 1;
            bandOffsets[1] = 2;
            pixelStride = 3;
            scanlineStride = 10;
            System.out.println(Arrays.toString(getBankIndices())+" "+Arrays.toString(getBandOffsets())
                +" "+getPixelStride()+" "+getScanlineStride()+" "+getOffset(1, 1, 1));
            // The subclass field hides SampleModel.numBands.
            numBands = 1;
            System.out.println(numBands+" "+getNumBands()+" "+getNumDataElements()
                +" "+Arrays.toString(getSampleSize())+" "+Arrays.toString(getBandOffsets()));
        }
    }
    static class View extends Raster {
        View(SampleModel m, Point p) { super(m,p); }
        View(SampleModel m, DataBuffer b, Point p) { super(m,b,p); }
        View(SampleModel m, DataBuffer b, Rectangle r, Point p, Raster parent) {
            super(m,b,r,p,parent);
        }
    }
    static class Mutable extends WritableRaster {
        void verifyFields() {
            System.out.println(minX+" "+minY+" "+width+" "+height+" "+sampleModelTranslateX+" "
                +sampleModelTranslateY+" "+numBands+" "+numDataElements+" "
                +(getParent()==parent)+" "+(getSampleModel()==sampleModel)+" "+(getDataBuffer()==dataBuffer));
            minX = 2;
            minY = 4;
            width = 2;
            height = 1;
            sampleModelTranslateX = 2;
            sampleModelTranslateY = 4;
            numBands = 1;
            numDataElements = 8;
            parent = null;
            sampleModel = new ComponentSampleModel(0, 2, 1, 2, 4, new int[]{0,1});
            dataBuffer = sampleModel.createDataBuffer();
            setSample(3, 4, 0, 41);
            System.out.println(getMinX()+" "+getMinY()+" "+getWidth()+" "+getHeight()+" "
                +getSampleModelTranslateX()+" "+getSampleModelTranslateY()+" "+getNumBands()+" "
                +getNumDataElements()+" "+numDataElements+" "+(getParent()==null)+" "
                +(getSampleModel()==sampleModel)+" "+(getDataBuffer()==dataBuffer)+" "+dataBuffer.getElem(2));
        }
        Mutable(SampleModel m, Point p) { super(m,p); }
        Mutable(SampleModel m, DataBuffer b, Point p) { super(m,b,p); }
        Mutable(SampleModel m, DataBuffer b, Rectangle r, Point p, WritableRaster parent) {
            super(m,b,r,p,parent);
        }
    }

    static void describe(Raster r) {
        DataBuffer b = r.getDataBuffer();
        System.out.println(r.getMinX()+","+r.getMinY()+" "+r.getWidth()+"x"+r.getHeight()+" "
            +r.getSampleModelTranslateX()+","+r.getSampleModelTranslateY()+" "
            +r.getNumBands()+" "+r.getNumDataElements()+" "+r.getTransferType()+" "
            +b.getDataType()+" "+b.getNumBanks()+" "+b.getSize()+" "
            +Arrays.toString(r.getSampleModel().getSampleSize()));
    }

    static void check(WritableRaster r) {
        describe(r);
        int x = r.getMinX(), y = r.getMinY(), n = r.getNumBands();
        int[] values = new int[6*n];
        for (int i=0; i<values.length; i++) values[i]=i*19+1;
        r.setPixels(x,y,3,2,values);
        System.out.println(Arrays.toString(r.getPixels(x,y,3,2,(int[])null)));
        Object row = r.getDataElements(x,y,3,1,null);
        System.out.println(Arrays.deepToString(new Object[]{row}));
        r.setDataElements(x,y+1,3,1,row);
        r.setDataElements(x,y,r.getDataElements(x+2,y+1,null));
        System.out.println(Arrays.toString(r.getPixel(x,y,(int[])null)));
        WritableRaster child=r.createWritableChild(x+1,y,2,2,10,-3,null);
        System.out.println((child.getParent()==r)+" "+(child.getDataBuffer()==r.getDataBuffer()));
        child.setSample(10,-2,0,47);
        System.out.println(r.getSample(x+1,y+1,0)+" "+child.getSample(10,-2,0));
        WritableRaster shifted=child.createWritableTranslatedChild(-2,5);
        System.out.println(Arrays.toString(shifted.getPixel(-2,6,(int[])null)));
        WritableRaster other=r.createCompatibleWritableRaster(3,2);
        other.setRect(-x,-y,r);
        System.out.println((other.getDataBuffer()!=r.getDataBuffer())+" "+Arrays.toString(other.getPixels(0,0,3,2,(int[])null)));
    }

    public static void main(String[] args) {
        new Reverse(3, 5).verifyFields();
        new Layout().verifyFields();
        Point p = new Point(-4,7);
        int[] banks={1,0}, offsets={2,0}, masks={0xf00,0xf0,0xf};
        check(Raster.createBandedRaster(0,3,2,2,p));
        check(Raster.createBandedRaster(3,3,2,5,banks,offsets,null));
        check(Raster.createBandedRaster(new DataBufferUShort(16,2),3,2,4,banks,offsets,p));
        check(Raster.createInterleavedRaster(0,3,2,3,null));
        check(Raster.createInterleavedRaster(1,3,2,12,3,offsets,p));
        check(Raster.createInterleavedRaster(new DataBufferByte(24),3,2,12,3,offsets,p));
        check(Raster.createPackedRaster(1,3,2,masks,p));
        check(Raster.createPackedRaster(3,3,2,3,8,null));
        check(Raster.createPackedRaster(0,3,2,1,2,p));
        check(Raster.createPackedRaster(new DataBufferInt(12),3,2,5,masks,p));
        check(Raster.createPackedRaster(new DataBufferUShort(6),3,2,4,null));

        WritableRaster reverse=Raster.createWritableRaster(new Reverse(3,2),p);
        check(reverse);
        System.out.println(Arrays.toString(((DataBufferInt)reverse.getDataBuffer()).getData()));
        try { Raster.createInterleavedRaster(new DataBufferByte(3),3,2,9,3,offsets,p); }
        catch (RasterFormatException e) { System.out.println("short buffer"); }
        try { Raster.createPackedRaster(new DataBufferInt(10,2),3,2,5,masks,p); }
        catch (RasterFormatException e) { System.out.println("multiple banks"); }
        SampleModel sm=new ComponentSampleModel(5,3,2,2,8,new int[]{1,0});
        DataBuffer b=sm.createDataBuffer();
        WritableRaster r=Raster.createWritableRaster(sm,b,p);
        Raster read=Raster.createRaster(sm,b,p);
        System.out.println((r.getSampleModel()==sm)+" "+(r.getDataBuffer()==b)+" "+(read instanceof WritableRaster));
        r.setPixel(-4,7,new double[]{3.25,4.75});
        r.setSample(-3,7,0,12.75f);
        r.setSamples(-4,8,3,1,1,new double[]{1.5,2.25,3.75});
        System.out.println(read.getSampleDouble(-4,7,0)+" "+read.getSampleFloat(-3,7,0));
        System.out.println(Arrays.toString(read.getPixels(-4,7,3,2,(double[])null)));
        Raster sub=read.createChild(-4,7,2,2,0,0,new int[]{1});
        System.out.println(Arrays.toString(sub.getSamples(0,0,2,2,0,(float[])null)));
        describe(Raster.createWritableRaster(sm,null));
        WritableRaster copy=r.createCompatibleWritableRaster();
        describe(copy);
        copy.setRect(4,-7,r);
        System.out.println(Arrays.toString(copy.getPixels(0,0,3,2,(double[])null)));
        WritableRaster floats=Raster.createWritableRaster(new BandedSampleModel(4,3,2,2),null);
        floats.setRect(copy);
        copy.setRect(floats);
        System.out.println(Arrays.toString(copy.getPixels(0,0,3,2,(float[])null)));
        describe(new Mutable(sm,p));
        describe(new View(sm,p));
        describe(new Mutable(sm,b,p));
        describe(new View(sm,b,p));
        Rectangle region=new Rectangle(-3,7,1,2);
        Mutable w=new Mutable(sm,b,region,p,r);
        View v=new View(sm,b,region,p,read);
        describe(w);
        describe(v);
        w.setSample(-3,8,0,98.5);
        System.out.println(v.getSampleDouble(-3,8,0)+" "+(v.getParent()==read)+" "+(w.getWritableParent()==r));
        w.verifyFields();
        try { Raster.createWritableRaster(sm,null,p); } catch (NullPointerException e) { System.out.println("buffer"); }
        try { Raster.createPackedRaster(0,3,2,3,4,null); } catch (IllegalArgumentException e) { System.out.println("bits"); }
        try { Raster.createInterleavedRaster(3,3,2,2,p); } catch (IllegalArgumentException e) { System.out.println("type"); }
        try { Raster.createBandedRaster(0,3,2,0,p); } catch (ArrayIndexOutOfBoundsException e) { System.out.println("bands"); }
        try { Raster.createWritableRaster(sm,new Point(Integer.MAX_VALUE,0)); } catch (RasterFormatException e) { System.out.println("overflow"); }
    }
}
