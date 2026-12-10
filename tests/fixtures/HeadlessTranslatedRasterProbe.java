import java.awt.image.*;
public final class HeadlessTranslatedRasterProbe {
    public static void main(String[] args) {
        for (int kind=1; kind<=13;kind++) {
            BufferedImage image=new BufferedImage(3,2,kind);
            WritableRaster r=image.getRaster();
            WritableRaster shifted=r.createWritableTranslatedChild(-3,7);
            Raster twice=shifted.createTranslatedChild(10,-11);
            shifted.setSample(-2,8,0,111);
            System.out.println(kind+":"+shifted.getBounds()+":"+twice.getBounds()
                +":"+twice.getSampleModelTranslateX()+":"+twice.getSampleModelTranslateY()
                +":"+r.getSample(1,1,0)+":"+twice.getSample(11,-10,0)
                +":"+(shifted.getParent()==r)+":"+(twice.getParent()==shifted));
            try { r.createWritableTranslatedChild(Integer.MAX_VALUE,0); }
            catch(Exception e) { System.out.println(e.getClass().getName()+":"+e.getMessage()); }
            try { r.createWritableTranslatedChild(0,Integer.MAX_VALUE); }
            catch(Exception e) { System.out.println(e.getClass().getName()+":"+e.getMessage()); }
        }
    }
}
