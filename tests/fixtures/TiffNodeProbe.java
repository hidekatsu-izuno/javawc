import javax.imageio.plugins.tiff.*;
import javax.imageio.metadata.IIOMetadata;
import javax.imageio.metadata.IIOMetadataNode;
import org.w3c.dom.NamedNodeMap;
import org.w3c.dom.Node;

public class TiffNodeProbe {
    static void print(Node node) {
        System.out.print(node.getNodeName());
        NamedNodeMap attributes = node.getAttributes();
        for (String key : new String[]{"number", "name", "value", "description",
                "parentTagNumber", "parentTagName", "tagSets", "keyword", "index", "red", "green", "blue",
                "year", "month", "day", "hour", "minute", "second"}) {
            Node value = attributes.getNamedItem(key);
            if (value != null) System.out.print(" " + key + "=" + value.getNodeValue());
        }
        System.out.println(" (" + node.getChildNodes().getLength() + ")");
        for (Node child = node.getFirstChild(); child != null; child = child.getNextSibling())
            print(child);
    }
    static void roundTrip(TIFFTagSet tags, TIFFField field) {
        Node root = field.getAsNativeNode();
        print(root);
        TIFFField copy = TIFFField.createFromMetadataNode(tags, root);
        System.out.println(copy.getTag().getName() + "/" + copy.getType() + "/" + copy.getCount());
        for (int i = 0; i < copy.getCount(); i++) {
            if (!copy.getValueAsString(i).equals(field.getValueAsString(i)))
                throw new AssertionError(field.getType());
            System.out.println(copy.getValueAsString(i));
        }
    }
    static class NativeTree extends IIOMetadata {
        private final Node root;
        NativeTree(String name, Node root) {
            super(false, name, null, null, null);
            this.root = root;
        }
        NativeTree(Node root, boolean standard) {
            super(standard, null, null, standard ? null : new String[]{"other", root.getNodeName()},
                    standard ? null : new String[]{"Other", "Native"});
            this.root = root;
        }
        public boolean isReadOnly() { return true; }
        public Node getAsTree(String format) { return root; }
        public void reset() { throw new UnsupportedOperationException(); }
        public void mergeTree(String format, Node node) { throw new UnsupportedOperationException(); }
    }
    static void metadata(BaselineTIFFTagSet tags) throws Exception {
        TIFFDirectory source = new TIFFDirectory(new TIFFTagSet[]{tags}, null);
        TIFFField width = new TIFFField(tags.getTag("ImageWidth"), 42);
        source.addTIFFField(width);
        source.addTIFFField(new TIFFField(tags.getTag("Compression"), 5));
        IIOMetadata m = source.getAsMetadata();
        String format = m.getNativeMetadataFormatName();
        System.out.println(format + "/" + m.isReadOnly() + "/" + m.isStandardMetadataFormatSupported());
        TIFFDirectory copy = TIFFDirectory.createFromMetadata(m);
        source.removeTIFFFields();
        System.out.println((copy == source) + "/" + (copy == TIFFDirectory.createFromMetadata(m))
                + "/" + (copy.getTIFFField(256) == width) + "/" + copy.getNumTIFFFields());
        Node root = m.getAsTree(format);
        print(root);
        m.reset();
        System.out.println(TIFFDirectory.createFromMetadata(m).getNumTIFFFields());
        m.setFromTree(format, root);
        System.out.println(TIFFDirectory.createFromMetadata(m).getTIFFField(256).getAsInt(0));
        TIFFDirectory external = TIFFDirectory.createFromMetadata(new NativeTree(format, root));
        System.out.println(external.getNumTIFFFields() + "/" + external.getTIFFField(259).getAsInt(0));
        print(m.getAsTree("javax_imageio_1.0"));
        external.addTIFFField(new TIFFField(tags.getTag("BitsPerSample"), 3, 4, new char[]{8,8,8,8}));
        external.addTIFFField(new TIFFField(tags.getTag("PhotometricInterpretation"), 2));
        external.addTIFFField(new TIFFField(tags.getTag("ExtraSamples"), 2));
        external.addTIFFField(new TIFFField(tags.getTag("Orientation"), 6));
        external.addTIFFField(new TIFFField(tags.getTag("Artist"), 2, 1, new String[]{"TiffNodeProbe"}));
        Node standard = external.getAsMetadata().getAsTree("javax_imageio_1.0");
        print(standard);
        TIFFDirectory fromStandard = TIFFDirectory.createFromMetadata(new NativeTree(standard, true));
        print(fromStandard.getAsMetadata().getAsTree(format));
        TIFFDirectory extra = TIFFDirectory.createFromMetadata(new NativeTree(root, false));
        System.out.println("extra " + extra.getTIFFField(256).getAsInt(0));
        m.setFromTree("javax_imageio_1.0", standard);
        print(m.getAsTree(format));
        try { m.getAsTree("wrong"); throw new AssertionError(); }
        catch (IllegalArgumentException ok) { System.out.println("format"); }
    }
    static javax.imageio.metadata.IIOMetadataNode value(String name, String text) {
        var node = new javax.imageio.metadata.IIOMetadataNode(name);
        node.setAttribute("value", text);
        return node;
    }
    static void tagSetErrors() throws Exception {
        var tags = BaselineTIFFTagSet.getInstance();
        var dir = new TIFFDirectory(new TIFFTagSet[]{tags}, null);
        dir.addTIFFField(new TIFFField(tags.getTag(256), 17));
        var meta = dir.getAsMetadata();
        String format = meta.getNativeMetadataFormatName();
        Node tree = meta.getAsTree(format);
        var ifd = (javax.imageio.metadata.IIOMetadataNode) tree.getFirstChild();
        for (String name : new String[]{"missing.tags.PrivateSet", "java.lang.String",
                "javax.imageio.plugins.tiff.TIFFTagSet", "javax.imageio.plugins.tiff.TIFFField",
                "java.lang.Record", "[I", "[[Ljava.lang.String;", "[Lmissing.tags.PrivateSet;"}) {
            ifd.setAttribute("tagSets", "javax.imageio.plugins.tiff.GeoTIFFTagSet," + name);
            try { meta.mergeTree(format, tree); throw new AssertionError(name); }
            catch (javax.imageio.metadata.IIOInvalidTreeException invalid) {
                System.out.println("not a tag set " + name + "/" + invalid.getMessage()
                        + "/" + (invalid.getOffendingNode() == ifd));
            } catch (RuntimeException ex) {
                System.out.println(ex.getClass().getName() + " / " + ex.getCause().getClass().getName()
                        + " / " + ex.getCause().getMessage());
            }
            var original = TIFFDirectory.createFromMetadata(meta);
            System.out.println(original.getTagSets().length + "/" + original.getTIFFField(256).getAsInt(0));
        }
        for (String name : new String[]{format, "javax_imageio_1.0"}) {
            for (int kind = 0; kind < (name.equals(format) ? 3 : 1); kind++) {
                var root = new javax.imageio.metadata.IIOMetadataNode(kind == 0 ? "wrong" : name);
                if (kind == 2) root.appendChild(new javax.imageio.metadata.IIOMetadataNode("wrong"));
                try { meta.mergeTree(name, root); throw new AssertionError(); }
                catch (javax.imageio.metadata.IIOInvalidTreeException invalid) {
                    System.out.println(invalid.getMessage() + "/" + (invalid.getOffendingNode() == root));
                }
            }
        }
        try { meta.mergeTree("unknown", null); throw new AssertionError(); }
        catch (IllegalArgumentException expected) { System.out.println("unknown format"); }
    }
    static void palette() throws Exception {
        var tags = BaselineTIFFTagSet.getInstance();
        TIFFDirectory d = new TIFFDirectory(new TIFFTagSet[]{tags}, null);
        d.addTIFFField(new TIFFField(tags.getTag(254), 4, 1, new long[]{3}));
        d.addTIFFField(new TIFFField(tags.getTag(262), 3));
        d.addTIFFField(new TIFFField(tags.getTag(277), 1));
        d.addTIFFField(new TIFFField(tags.getTag(258), 2));
        d.addTIFFField(new TIFFField(tags.getTag(320), 3, 12,
                new char[]{0,256,257,65535, 513,514,32768,0, 65534,0,257,1028}));
        d.addTIFFField(new TIFFField(tags.getTag(306), 2, 1, new String[]{"2026:02:07 09:05:03"}));
        Node tree = d.getAsMetadata().getAsTree("javax_imageio_1.0");
        print(tree);
        d.removeTIFFField(254);
        tree = d.getAsMetadata().getAsTree("javax_imageio_1.0");
        TIFFDirectory copy = TIFFDirectory.createFromMetadata(new NativeTree(tree, true));
        print(copy.getAsMetadata().getAsTree("javax_imageio_tiff_image_1.0"));

        var root = new javax.imageio.metadata.IIOMetadataNode("javax_imageio_1.0");
        var data = new javax.imageio.metadata.IIOMetadataNode("Data");
        root.appendChild(data);
        data.appendChild(value("BitsPerSample", "4 4 4"));
        var chroma = new javax.imageio.metadata.IIOMetadataNode("Chroma");
        root.appendChild(chroma);
        chroma.appendChild(value("NumChannels", "3"));
        var palette = new javax.imageio.metadata.IIOMetadataNode("Palette");
        chroma.appendChild(palette);
        for (int n : new int[]{2, 0, 5}) {
            var entry = new javax.imageio.metadata.IIOMetadataNode("PaletteEntry");
            entry.setAttribute("index", Integer.toString(n % 3));
            entry.setAttribute("red", Integer.toString(n));
            entry.setAttribute("green", "255");
            entry.setAttribute("blue", "1");
            palette.appendChild(entry);
        }
        var doc = new javax.imageio.metadata.IIOMetadataNode("Document");
        root.appendChild(doc);
        var date = new javax.imageio.metadata.IIOMetadataNode("ImageCreationTime");
        doc.appendChild(date);
        date.setAttribute("year", "2025");
        for (String key : new String[]{"month","day","hour","minute","second"})
            date.setAttribute(key, "7");
        copy = TIFFDirectory.createFromMetadata(new NativeTree(root, true));
        print(copy.getAsMetadata().getAsTree("javax_imageio_tiff_image_1.0"));

        // Check the last blue sample without dumping all 196608 values.
        var last = new javax.imageio.metadata.IIOMetadataNode("PaletteEntry");
        last.setAttribute("index", "65535");
        last.setAttribute("red", "0");
        last.setAttribute("green", "1");
        last.setAttribute("blue", "255");
        palette.appendChild(last);
        var map = TIFFDirectory.createFromMetadata(new NativeTree(root, true)).getTIFFField(320);
        System.out.println(map.getCount() + "/" + map.getAsInt(131071) + "/" + map.getAsInt(196607));
    }
    static void defaultsAndText() throws Exception {
        var tags = BaselineTIFFTagSet.getInstance();
        TIFFDirectory d = new TIFFDirectory(new TIFFTagSet[]{tags}, null);
        d.addTIFFField(new TIFFField(tags.getTag(259), 7));
        d.addTIFFField(new TIFFField(tags.getTag(262), 1));
        d.addTIFFField(new TIFFField(tags.getTag(338), 3, 3, new char[]{0, 2, 1}));
        d.addTIFFField(new TIFFField(tags.getTag(306), 2, 1, new String[]{"short"}));
        print(d.getAsMetadata().getAsTree("javax_imageio_1.0"));
        d.removeTIFFField(259);
        d.addTIFFField(new TIFFField(tags.getTag(262), 3));
        d.addTIFFField(new TIFFField(tags.getTag(266), 2));
        print(d.getAsMetadata().getAsTree("javax_imageio_1.0"));
        d.addTIFFField(new TIFFField(tags.getTag(262), 2));
        d.addTIFFField(new TIFFField(tags.getTag(513), 4, 1, new long[]{123}));
        print(d.getAsMetadata().getAsTree("javax_imageio_1.0"));

        d.removeTIFFFields();
        d.addTIFFField(new TIFFField(tags.getTag(262), 5));
        d.addTIFFField(new TIFFField(tags.getTag(258), 3, 3, new char[]{8, 8, 8}));
        print(d.getAsMetadata().getAsTree("javax_imageio_1.0"));
        d.addTIFFField(new TIFFField(tags.getTag(277), 4));
        print(d.getAsMetadata().getAsTree("javax_imageio_1.0"));

        var root = new javax.imageio.metadata.IIOMetadataNode("javax_imageio_1.0");
        var text = new javax.imageio.metadata.IIOMetadataNode("Text");
        root.appendChild(text);
        for (String key : new String[]{"TITLE", "author", "Description", "Artist", "Author", "Make"}) {
            var entry = value("TextEntry", key.equals("Make") ? "" : key);
            entry.setAttribute("keyword", key);
            text.appendChild(entry);
        }
        text.appendChild(value("TextEntry", "ignored"));
        var copy = TIFFDirectory.createFromMetadata(new NativeTree(root, true));
        print(copy.getAsMetadata().getAsTree("javax_imageio_tiff_image_1.0"));
    }
    static void standardRoundTrips() throws Exception {
        var tags = BaselineTIFFTagSet.getInstance();
        String format = "javax_imageio_1.0";
        // Without BitsPerSample, an Exif IFD implies 8-bit samples. Explicit
        // values take precedence, including when the IFD itself is empty.
        var parent = ExifParentTIFFTagSet.getInstance();
        var pointer = parent.getTag("ExifIFDPointer");
        for (int photo : new int[]{0, 1, 2}) {
            var exif = new TIFFDirectory(new TIFFTagSet[]{tags, parent}, null);
            var child = new TIFFDirectory(new TIFFTagSet[]{ExifTIFFTagSet.getInstance()}, pointer);
            exif.addTIFFField(new TIFFField(pointer, TIFFTag.TIFF_LONG, 123L, child));
            exif.addTIFFField(new TIFFField(tags.getTag(262), photo));
            print(exif.getAsMetadata().getAsTree(format));
            exif.addTIFFField(new TIFFField(tags.getTag(258), 16));
            print(exif.getAsMetadata().getAsTree(format));
        }
        int[] textTags = {269, 270, 271, 272, 285, 305, 315, 316, 333, 33432};
        var text = new TIFFDirectory(new TIFFTagSet[]{tags}, null);
        for (int tag : textTags) {
            text.addTIFFField(new TIFFField(tags.getTag(tag), TIFFTag.TIFF_ASCII, 2,
                    new String[]{"first " + tag, "second " + tag}));
        }
        Node tree = text.getAsMetadata().getAsTree(format);
        print(tree);
        var copy = TIFFDirectory.createFromMetadata(new NativeTree(tree, true));
        for (int tag : textTags) {
            var field = copy.getTIFFField(tag);
            System.out.println("text " + tag + " " + field.getCount() + " " + field.getAsString(0));
        }
        int[] compressions = {1, 2, 3, 4, 5, 6, 7, 8, 32773, 32946, 65535};
        for (int i = 0; i < compressions.length; i++) {
            var d = new TIFFDirectory(new TIFFTagSet[]{tags}, null);
            d.addTIFFField(new TIFFField(tags.getTag(259), compressions[i]));
            d.addTIFFField(new TIFFField(tags.getTag(262), 2));
            d.addTIFFField(new TIFFField(tags.getTag(266), 1 + i % 2));
            d.addTIFFField(new TIFFField(tags.getTag(274), 1 + i % 8));
            d.addTIFFField(new TIFFField(tags.getTag(277), 4));
            d.addTIFFField(new TIFFField(tags.getTag(284), 1 + i % 2));
            d.addTIFFField(new TIFFField(tags.getTag(258), 3, 4, new char[]{8, 12, 16, 1}));
            d.addTIFFField(new TIFFField(tags.getTag(338), 3, 2,
                    new char[]{(char) (i % 3), (char) ((i + 1) % 3)}));
            d.addTIFFField(new TIFFField(tags.getTag(339), 1 + i % 4));
            tree = d.getAsMetadata().getAsTree(format);
            print(tree);
            copy = TIFFDirectory.createFromMetadata(new NativeTree(tree, true));
            for (TIFFField field : copy.getTIFFFields()) {
                System.out.print("restored " + field.getTagNumber() + " " + field.getType());
                for (int j = 0; j < field.getCount(); j++)
                    System.out.print(" " + field.getValueAsString(j));
                System.out.println();
            }
        }
    }
    static void standardFields() throws Exception {
        var tags = BaselineTIFFTagSet.getInstance();
        String format = "javax_imageio_1.0";
        for (int unit : new int[]{-1, 0, 1, 2, 3, 4}) {
            for (int mask = 0; mask < 4; mask++) {
                var d = new TIFFDirectory(new TIFFTagSet[]{tags}, null);
                if (unit >= 0) d.addTIFFField(new TIFFField(tags.getTag(296), unit));
                for (int axis = 0; axis < 2; axis++) {
                    if ((mask & (1 << axis)) != 0)
                        d.addTIFFField(new TIFFField(tags.getTag(282 + axis), 5, 1,
                            new long[][]{{1234567, 1001 + axis}}));
                    d.addTIFFField(new TIFFField(tags.getTag(286 + axis), 5, 1,
                        new long[][]{{7 + axis, 13}}));
                }
                System.out.println("unit " + unit + " mask " + mask);
                print(d.getAsMetadata().getAsTree(format));
            }
        }
        for (int photo = 0; photo <= 10; photo++) {
            var d = new TIFFDirectory(new TIFFTagSet[]{tags}, null);
            d.addTIFFField(new TIFFField(tags.getTag(262), photo));
            d.addTIFFField(new TIFFField(tags.getTag(274), photo));
            d.addTIFFField(new TIFFField(tags.getTag(259), photo));
            d.addTIFFField(new TIFFField(tags.getTag(339), (photo % 4) + 1));
            d.addTIFFField(new TIFFField(tags.getTag(258), 3, 3, new char[]{1, 12, 16}));
            System.out.println("photo " + photo);
            print(d.getAsMetadata().getAsTree(format));
        }
        for (String compression : new String[]{"Old JPEG", "old jpeg", "JPEG", "ignored"}) {
            var root = new javax.imageio.metadata.IIOMetadataNode(format);
            var group = new javax.imageio.metadata.IIOMetadataNode("Compression");
            root.appendChild(group);
            group.appendChild(value("CompressionTypeName", compression));
            var d = TIFFDirectory.createFromMetadata(new NativeTree(root, true));
            print(d.getAsMetadata().getAsTree("javax_imageio_tiff_image_1.0"));
        }
        for (String space : new String[]{"RGB", "GRAY", "CMY", "CMYK", "Lab", "YCbCr", "XYZ", null}) {
            for (String sample : new String[]{"Index", "Real", "SignedIntegral", "UnsignedIntegral"}) {
                var root = new javax.imageio.metadata.IIOMetadataNode(format);
                var chroma = new javax.imageio.metadata.IIOMetadataNode("Chroma");
                root.appendChild(chroma);
                var cs = new javax.imageio.metadata.IIOMetadataNode("ColorSpaceType");
                if (space != null) {
                    cs.setAttribute("name", space);
                    chroma.appendChild(cs);
                }
                chroma.appendChild(value("BlackIsZero", "FALSE"));
                chroma.appendChild(value("NumChannels", "3"));
                var data = new javax.imageio.metadata.IIOMetadataNode("Data");
                root.appendChild(data);
                data.appendChild(value("BitsPerSample", "8  8 8"));
                data.appendChild(value("SampleFormat", sample));
                data.appendChild(value("SampleMSB", "7 0 7"));
                System.out.println(space + " " + sample);
                var d = TIFFDirectory.createFromMetadata(new NativeTree(root, true));
                print(d.getAsMetadata().getAsTree("javax_imageio_tiff_image_1.0"));
            }
        }
    }
    static void dimensions() throws Exception {
        var tags = BaselineTIFFTagSet.getInstance();
        for (int unit = 1; unit <= 3; unit++) {
            TIFFDirectory d = new TIFFDirectory(new TIFFTagSet[]{tags}, null);
            d.addTIFFField(new TIFFField(tags.getTag(296), unit));
            for (int tag : new int[]{282, 283, 286, 287}) {
                long n = tag == 282 ? 300 : tag == 283 ? 150 : 1;
                d.addTIFFField(new TIFFField(tags.getTag(tag), 5, 1, new long[][]{{n, tag < 286 ? 1 : 2}}));
            }
            Node tree = d.getAsMetadata().getAsTree("javax_imageio_1.0");
            print(tree);
            TIFFDirectory copy = TIFFDirectory.createFromMetadata(new NativeTree(tree, true));
            print(copy.getAsMetadata().getAsTree("javax_imageio_tiff_image_1.0"));
        }
        for (String axis : new String[]{"HorizontalPixelSize", "VerticalPixelSize"}) {
            Node root = new javax.imageio.metadata.IIOMetadataNode("javax_imageio_1.0");
            Node dim = new javax.imageio.metadata.IIOMetadataNode("Dimension");
            root.appendChild(dim);
            dim.appendChild(value("PixelAspectRatio", "2.0"));
            dim.appendChild(value(axis, "0.5"));
            print(TIFFDirectory.createFromMetadata(new NativeTree(root, true)).getAsMetadata()
                    .getAsTree("javax_imageio_tiff_image_1.0"));
        }
    }
    static void nested() throws Exception {
        var parent = ExifParentTIFFTagSet.getInstance();
        var exif = ExifTIFFTagSet.getInstance();
        var interop = ExifInteroperabilityTagSet.getInstance();
        var link = parent.getTag("ExifIFDPointer");
        var innerLink = exif.getTag("InteroperabilityIFD");
        TIFFDirectory root = new TIFFDirectory(new TIFFTagSet[]{parent, FaxTIFFTagSet.getInstance(),
                ExifGPSTagSet.getInstance(), GeoTIFFTagSet.getInstance()}, null);
        TIFFDirectory sub = new TIFFDirectory(new TIFFTagSet[]{exif}, link);
        TIFFDirectory inner = new TIFFDirectory(new TIFFTagSet[]{interop}, innerLink);
        inner.addTIFFField(new TIFFField(interop.getTag(1), TIFFTag.TIFF_ASCII, 1, new String[]{"R98"}));
        sub.addTIFFField(new TIFFField(innerLink, TIFFTag.TIFF_LONG, 333L, inner));
        sub.addTIFFField(new TIFFField(exif.getTag(36864), TIFFTag.TIFF_UNDEFINED, 4,
                new byte[]{48, 50, 51, 49}));
        root.addTIFFField(new TIFFField(link, TIFFTag.TIFF_LONG, 111L, sub));
        var source = root.getAsMetadata();
        String format = source.getNativeMetadataFormatName();
        Node tree = source.getAsTree(format);
        var child = (javax.imageio.metadata.IIOMetadataNode)tree.getFirstChild().getFirstChild();
        for (int pass = 0; pass < 2; pass++) {
            if (pass == 0) child.setAttribute("parentTagNumber", "34853");
            else {
                child.setAttribute("parentTagNumber", "34665");
                child.removeAttribute("parentTagName");
            }
            TIFFDirectory copy = TIFFDirectory.createFromMetadata(new NativeTree(format, tree));
            TIFFField pointer = copy.getTIFFField(34665);
            TIFFField nested = pointer.getDirectory().getTIFFField(40965);
            System.out.println(copy.getTagSets().length + "/" + pointer.getType() + "/"
                    + pointer.getAsLong(0) + "/" + nested.getType() + "/"
                    + nested.getDirectory().getTIFFField(1).getAsString(0));
            print(copy.getAsMetadata().getAsTree(format));
        }
        // A late error must not install any earlier fields or tag sets.
        var target = new TIFFDirectory(new TIFFTagSet[]{BaselineTIFFTagSet.getInstance()}, null).getAsMetadata();
        tree.getFirstChild().appendChild(new javax.imageio.metadata.IIOMetadataNode("bad"));
        try { target.mergeTree(format, tree); throw new AssertionError(); }
        catch (javax.imageio.metadata.IIOInvalidTreeException expected) {
            System.out.println(expected.getMessage() + "/" +
                    (expected.getOffendingNode() == tree.getFirstChild().getLastChild()));
            var original = TIFFDirectory.createFromMetadata(target);
            System.out.println("unchanged " + original.getNumTIFFFields() + "/" + original.getTagSets().length);
        }
    }
    // OpenJDK rejects the standard tree it emits for this LONG-only tag.
    // Compare javawc's restored field to the original explicitly typed field.
    static void newSubfileType(boolean restore) throws Exception {
        var tags = BaselineTIFFTagSet.getInstance();
        int tag = BaselineTIFFTagSet.TAG_NEW_SUBFILE_TYPE;
        String format = "javax_imageio_1.0";
        for (long bit : new long[]{1, 2, 4}) {
            var source = new TIFFDirectory(new TIFFTagSet[]{tags}, null);
            var field = new TIFFField(tags.getTag(tag), TIFFTag.TIFF_LONG, 1, new long[]{bit});
            source.addTIFFField(field);
            Node tree = source.getAsMetadata().getAsTree(format);
            if (restore) {
                var target = new TIFFDirectory(new TIFFTagSet[]{tags}, null).getAsMetadata();
                target.mergeTree(format, tree);
                field = TIFFDirectory.createFromMetadata(target).getTIFFField(tag);
            }
            System.out.println(field.getType() + "/" + field.getCount() + "/" + field.getAsLongs()[0]);
        }
    }

    static void transparencyMask(boolean restore) throws Exception {
        var tags = BaselineTIFFTagSet.getInstance();
        String format = "javax_imageio_1.0";
        for (int photo : new int[]{0, 1, 2, 4}) {
            var source = new TIFFDirectory(new TIFFTagSet[]{tags}, null);
            source.addTIFFField(new TIFFField(tags.getTag(262), photo));
            long flag = photo == 1 ? 1 : 4;
            source.addTIFFField(new TIFFField(tags.getTag(254), TIFFTag.TIFF_LONG, 1, new long[]{flag}));
            var metadata = source.getAsMetadata();
            for (boolean reverse : new boolean[]{false, true}) {
                Node tree = metadata.getAsTree(format);
                if (reverse) {
                    Node document = ((IIOMetadataNode) tree).getElementsByTagName("Document").item(0);
                    tree.removeChild(document);
                    tree.insertBefore(document, tree.getFirstChild());
                }
                // As above, use the original typed fields on the reference JVM.
                var actual = source;
                if (restore) {
                    var target = new TIFFDirectory(new TIFFTagSet[]{tags}, null).getAsMetadata();
                    target.mergeTree(format, tree);
                    actual = TIFFDirectory.createFromMetadata(target);
                }
                System.out.println("mask " + reverse + " " + actual.getTIFFField(262).getAsInt(0)
                    + "/" + actual.getTIFFField(254).getAsLongs()[0]);
            }
        }
        // Only a mask declaration in this merge can change grayscale into
        // a mask. A previous directory entry must not affect the next tree.
        var prior = new TIFFDirectory(new TIFFTagSet[]{tags}, null);
        prior.addTIFFField(new TIFFField(tags.getTag(254), TIFFTag.TIFF_LONG, 1, new long[]{4}));
        var target = prior.getAsMetadata();
        var gray = new TIFFDirectory(new TIFFTagSet[]{tags}, null);
        gray.addTIFFField(new TIFFField(tags.getTag(262), 1));
        target.mergeTree(format, gray.getAsMetadata().getAsTree(format));
        System.out.println("prior mask " + TIFFDirectory.createFromMetadata(target)
            .getTIFFField(262).getAsInt(0));
    }
    public static void main(String[] args) throws Exception {
        newSubfileType(args.length > 0 && args[0].equals("restore"));
        transparencyMask(args.length > 0 && args[0].equals("restore"));
        TIFFTag any = new TIFFTag("Any", 60000, 0x3ffe);
        Object[] data = {new byte[] {-1}, new String[] {"a,b"}, new char[] {65535},
                new long[] {4294967295L}, new long[][] {{123L, 3L}}, new byte[] {-128},
                new byte[] {-2, 7, -1}, new short[] {-5}, new int[] {-25}, new int[][] {{-3, 2}},
                new float[] {12.5f}, new double[] {-5.75}, new long[] {72}};
        for (int i = 0; i < data.length; i++)
            roundTrip(null, new TIFFField(any, i + 1, i == 6 ? 3 : 1, data[i]));
        var base = BaselineTIFFTagSet.getInstance();
        metadata(base);
        nested();
        dimensions();
        standardFields();
        standardRoundTrips();
        palette();
        tagSetErrors();
        defaultsAndText();
        var parent = ExifParentTIFFTagSet.getInstance().getTag("ExifIFDPointer");
        var dir = new TIFFDirectory(new TIFFTagSet[] {base, GeoTIFFTagSet.getInstance()}, parent);
        dir.addTIFFField(new TIFFField(base.getTag("Compression"), 5));
        dir.addTIFFField(new TIFFField(base.getTag("ImageWidth"), 65432));
        dir.addTIFFField(new TIFFField(base.getTag("BitsPerSample"), 3, 3, new char[]{8,8,8}));
        for (TIFFField f : dir.getTIFFFields()) roundTrip(base, f);
        try { TIFFField.createFromMetadataNode(base, null); throw new AssertionError(); }
        catch (IllegalArgumentException expected) { System.out.println("null"); }
        try { TIFFField.createFromMetadataNode(base, new javax.imageio.metadata.IIOMetadataNode("bad"));
              throw new AssertionError(); }
        catch (IllegalArgumentException expected) { System.out.println("bad"); }
        print(new TIFFField(parent, TIFFTag.TIFF_LONG, 42L, dir).getAsNativeNode());
    }
}
