import java.awt.*;
import java.awt.image.BufferedImage;

public class GraphicsRegionProbe {
    static void sample(BufferedImage d, boolean complete) {
        if (!complete) throw new AssertionError();
        for (int y = 0; y < d.getHeight(); y++) {
            String row = "";
            for (int x = 0; x < d.getWidth(); x++) {
                row += Integer.toHexString(d.getRGB(x,y)) + " ";
                d.setRGB(x,y,0xff222222);
            }
            System.out.println(row);
        }
    }

    public static void main(String[] args) {
        BufferedImage s = new BufferedImage(4, 2, BufferedImage.TYPE_INT_ARGB);
        s.setRGB(0,0,4,2,new int[]{0xff00ff00, 0x80ff0000, 0, 0xff0000ff,
                0xffff00ff, 0xff123456, 0xffffffff, 0xffffff00},0,4);
        BufferedImage d = new BufferedImage(10, 6, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = d.createGraphics();
        sample(d,g.drawImage(s,1,1,Color.BLUE,null));
        sample(d,g.drawImage(s,1,1,8,4,Color.YELLOW,null));
        sample(d,g.drawImage(s,1,1,9,5,1,0,3,2,null));
        sample(d,g.drawImage(s,9,1,1,5,0,0,4,2,Color.CYAN,null));
        sample(d,g.drawImage(s,1,1,9,5,4,2,0,0,null));
        sample(d,g.drawImage(s,1,1,9,5,-1,0,3,2,Color.RED,null));
        sample(d,g.drawImage(s,1,1,9,5,1,0,1,2,null));
        sample(d,g.drawImage(s,1,1,9,5,7,0,9,2,null));
        sample(d,g.drawImage(null,1,1,Color.BLUE,null));
        g.setComposite(AlphaComposite.Src);
        sample(d,g.drawImage(s,1,1,new Color(0x800000ff,true),null));
        sample(d,g.drawImage(s,1,1,4,2,null,null));
        g.translate(1,1);
        g.setClip(0,0,6,4);
        sample(d,g.drawImage(s,0,4,8,0,0,0,4,2,null));
        g.scale(2,2);
        sample(d,g.drawImage(s,0,0,3,2,1,0,4,2,Color.BLUE,null));
        g.dispose();
    }
}
