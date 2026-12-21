import java.awt.*;
import java.awt.image.*;

public class VolatileImageProbe {
    static class Custom extends VolatileImage {
        final BufferedImage backing = new BufferedImage(1,1,BufferedImage.TYPE_INT_RGB);
        public int getWidth(){return 1;}
        public int getHeight(){return 1;}
        public int getWidth(ImageObserver observer){return getWidth();}
        public int getHeight(ImageObserver observer){return getHeight();}
        public Graphics2D createGraphics(){return backing.createGraphics();}
        public BufferedImage getSnapshot(){return backing;}
        public Object getProperty(String name, ImageObserver observer){return UndefinedProperty;}
        public int validate(GraphicsConfiguration gc){return IMAGE_OK;}
        public boolean contentsLost(){return false;}
        public ImageCapabilities getCapabilities(){return new ImageCapabilities(false);}
        void opaque(){transparency=Transparency.OPAQUE;}
    }
    static void sample(VolatileImage v, GraphicsConfiguration gc) throws Exception {
        System.out.println(v.getWidth()+"x"+v.getHeight()+" "+v.getWidth(null)+"x"+v.getHeight(null)
            +" "+v.getTransparency()+" "+v.getCapabilities().isAccelerated()+" "+v.getCapabilities().isTrueVolatile());
        System.out.println(v.contentsLost()+" "+v.validate(gc)+" "+v.validate(null)+" "+v.contentsLost());
        BufferedImage before=v.getSnapshot();
        Graphics2D g=v.createGraphics();
        System.out.println(before.getType()+" "+before.getRGB(0,0)+" "+g.getColor().getRGB()+" "+g.getBackground().getRGB());
        g.setColor(Color.RED);
        g.fillRect(1,0,1,1);
        g.dispose();
        BufferedImage after=v.getSnapshot();
        System.out.println(before.getRGB(1,0)+" "+after.getRGB(1,0)+" "+(before==after));
        after.setRGB(1,0,0);
        BufferedImage dest = new BufferedImage(4,3,BufferedImage.TYPE_INT_ARGB);
        Graphics copy = dest.getGraphics();
        System.out.println(copy.drawImage(v,1,1,null)+" "+dest.getRGB(2,1));
        copy.dispose();
        PixelGrabber grab=new PixelGrabber(v,1,0,1,1,true);
        System.out.println(grab.grabPixels(1000)+" "+((int[])grab.getPixels())[0]+" "+(v.getProperty("missing",null)==Image.UndefinedProperty));
        v.flush();
        System.out.println(v.contentsLost()+" "+v.validate(gc)+" "+v.getSnapshot().getRGB(1,0));
    }
    public static void main(String[] args) throws Exception {
        BufferedImage base=new BufferedImage(3,2,BufferedImage.TYPE_INT_ARGB);
        Graphics2D g=base.createGraphics();
        GraphicsConfiguration gc=g.getDeviceConfiguration();
        Custom custom=new Custom();
        System.out.println(custom.getTransparency());
        custom.opaque();
        System.out.println(custom.getTransparency()+" "+(custom.getSource()==custom.backing.getSource()));
        GraphicsDevice device=gc.getDevice();
        System.out.println(device.getIDstring()+" "+device.getType()+" "+device.getConfigurations().length+" "+(device.getDefaultConfiguration()==gc));
        System.out.println(gc.getBounds().width+" "+gc.getDefaultTransform().isIdentity()+" "+gc.getNormalizingTransform().isIdentity());
        System.out.println(gc.getImageCapabilities().isAccelerated()+" "+base.getCapabilities(gc).isAccelerated()+" "+gc.createCompatibleImage(1,1).getType());
        sample(gc.createCompatibleVolatileImage(3,2),gc);
        sample(gc.createCompatibleVolatileImage(3,2,Transparency.TRANSLUCENT),gc);
        sample(gc.createCompatibleVolatileImage(3,2,Transparency.BITMASK),gc);
        ImageCapabilities caps=new ImageCapabilities(false);
        BufferedImage mask=gc.createCompatibleImage(4,1,Transparency.BITMASK);
        DirectColorModel model=(DirectColorModel)mask.getColorModel();
        System.out.println(mask.getType()+" "+mask.getTransparency()+" "+model.getAlphaMask()
            +" "+model.getComponentSize(3)+" "+mask.getSampleModel().getSampleSize(3));
        mask.setRGB(0,0,4,1,new int[]{0x00123456,0x7f123456,0x80123456,0xff123456},0,4);
        for(int i=0;i<4;i++){
            int raw=((int[])mask.getRaster().getDataElements(i,0,null))[0];
            System.out.println(raw+" "+mask.getRGB(i,0)+" "+model.getRGB(raw)+" "+mask.getRaster().getSample(i,0,3));
        }
        System.out.println((caps.clone()!=caps)+" "+gc.getColorModel(Transparency.BITMASK).getPixelSize()+" "+(gc.getColorModel(-1)==null));
        VolatileImage v=gc.createCompatibleVolatileImage(2,1,caps,Transparency.TRANSLUCENT);
        Graphics paint=v.getGraphics();
        paint.fillRect(0,0,1,1);
        paint.dispose();
        System.out.println(v.getSnapshot().getRGB(0,0)+" "+v.validate(null)+" "+v.getSnapshot().getRGB(0,0));
        try {gc.createCompatibleVolatileImage(0,2);} catch(IllegalArgumentException e){System.out.println("size");}
        try {gc.createCompatibleVolatileImage(1,1,4);} catch(IllegalArgumentException e){System.out.println("mode");}
        try {gc.createCompatibleVolatileImage(1,1,new ImageCapabilities(true));} catch(AWTException e){System.out.println(e.getMessage());}
        g.dispose();
    }
}
