use super::{Class, Class::*};
impl Class {
    pub(in crate::wasm::bytecode) const ALL: &[Self] = &[
        ContextFactory,
        Parameters,
        Image,
        Operation,
        Producer,
        Context,
        Factory,
        ImageProducer,
        Consumer,
    ];
    pub(in crate::wasm::bytecode) fn name(self) -> &'static str {
        match self {
            ContextFactory => "java/awt/image/renderable/ContextualRenderedImageFactory",
            Parameters => "java/awt/image/renderable/ParameterBlock",
            Image => "java/awt/image/renderable/RenderableImage",
            Operation => "java/awt/image/renderable/RenderableImageOp",
            Producer => "java/awt/image/renderable/RenderableImageProducer",
            Context => "java/awt/image/renderable/RenderContext",
            Factory => "java/awt/image/renderable/RenderedImageFactory",
            ImageProducer => "java/awt/image/ImageProducer",
            Consumer => "java/awt/image/ImageConsumer",
        }
    }
}
pub(super) fn entries(class: Class) -> &'static [(&'static str, &'static str)] {
    match class {
        ContextFactory => &[
            (
                "mapRenderContext",
                "(ILjava/awt/image/renderable/RenderContext;Ljava/awt/image/renderable/ParameterBlock;Ljava/awt/image/renderable/RenderableImage;)Ljava/awt/image/renderable/RenderContext;",
            ),
            (
                "create",
                "(Ljava/awt/image/renderable/RenderContext;Ljava/awt/image/renderable/ParameterBlock;)Ljava/awt/image/RenderedImage;",
            ),
            (
                "getBounds2D",
                "(Ljava/awt/image/renderable/ParameterBlock;)Ljava/awt/geom/Rectangle2D;",
            ),
            (
                "getProperty",
                "(Ljava/awt/image/renderable/ParameterBlock;Ljava/lang/String;)Ljava/lang/Object;",
            ),
            ("getPropertyNames", "()[Ljava/lang/String;"),
            ("isDynamic", "()Z"),
        ],
        Parameters => &[
            ("<init>", "()V"),
            ("<init>", "(Ljava/util/Vector;)V"),
            ("<init>", "(Ljava/util/Vector;Ljava/util/Vector;)V"),
            ("shallowClone", "()Ljava/lang/Object;"),
            ("clone", "()Ljava/lang/Object;"),
            (
                "addSource",
                "(Ljava/lang/Object;)Ljava/awt/image/renderable/ParameterBlock;",
            ),
            ("getSource", "(I)Ljava/lang/Object;"),
            (
                "setSource",
                "(Ljava/lang/Object;I)Ljava/awt/image/renderable/ParameterBlock;",
            ),
            ("getRenderedSource", "(I)Ljava/awt/image/RenderedImage;"),
            (
                "getRenderableSource",
                "(I)Ljava/awt/image/renderable/RenderableImage;",
            ),
            ("getNumSources", "()I"),
            ("getSources", "()Ljava/util/Vector;"),
            ("setSources", "(Ljava/util/Vector;)V"),
            ("removeSources", "()V"),
            ("getNumParameters", "()I"),
            ("getParameters", "()Ljava/util/Vector;"),
            ("setParameters", "(Ljava/util/Vector;)V"),
            ("removeParameters", "()V"),
            (
                "add",
                "(Ljava/lang/Object;)Ljava/awt/image/renderable/ParameterBlock;",
            ),
            ("add", "(B)Ljava/awt/image/renderable/ParameterBlock;"),
            ("add", "(C)Ljava/awt/image/renderable/ParameterBlock;"),
            ("add", "(S)Ljava/awt/image/renderable/ParameterBlock;"),
            ("add", "(I)Ljava/awt/image/renderable/ParameterBlock;"),
            ("add", "(J)Ljava/awt/image/renderable/ParameterBlock;"),
            ("add", "(F)Ljava/awt/image/renderable/ParameterBlock;"),
            ("add", "(D)Ljava/awt/image/renderable/ParameterBlock;"),
            (
                "set",
                "(Ljava/lang/Object;I)Ljava/awt/image/renderable/ParameterBlock;",
            ),
            ("set", "(BI)Ljava/awt/image/renderable/ParameterBlock;"),
            ("set", "(CI)Ljava/awt/image/renderable/ParameterBlock;"),
            ("set", "(SI)Ljava/awt/image/renderable/ParameterBlock;"),
            ("set", "(II)Ljava/awt/image/renderable/ParameterBlock;"),
            ("set", "(JI)Ljava/awt/image/renderable/ParameterBlock;"),
            ("set", "(FI)Ljava/awt/image/renderable/ParameterBlock;"),
            ("set", "(DI)Ljava/awt/image/renderable/ParameterBlock;"),
            ("getObjectParameter", "(I)Ljava/lang/Object;"),
            ("getByteParameter", "(I)B"),
            ("getCharParameter", "(I)C"),
            ("getShortParameter", "(I)S"),
            ("getIntParameter", "(I)I"),
            ("getLongParameter", "(I)J"),
            ("getFloatParameter", "(I)F"),
            ("getDoubleParameter", "(I)D"),
            ("getParamClasses", "()[Ljava/lang/Class;"),
        ],
        Image => &[
            ("getSources", "()Ljava/util/Vector;"),
            ("getProperty", "(Ljava/lang/String;)Ljava/lang/Object;"),
            ("getPropertyNames", "()[Ljava/lang/String;"),
            ("isDynamic", "()Z"),
            ("getWidth", "()F"),
            ("getHeight", "()F"),
            ("getMinX", "()F"),
            ("getMinY", "()F"),
            (
                "createScaledRendering",
                "(IILjava/awt/RenderingHints;)Ljava/awt/image/RenderedImage;",
            ),
            ("createDefaultRendering", "()Ljava/awt/image/RenderedImage;"),
            (
                "createRendering",
                "(Ljava/awt/image/renderable/RenderContext;)Ljava/awt/image/RenderedImage;",
            ),
        ],
        Operation => &[
            (
                "<init>",
                "(Ljava/awt/image/renderable/ContextualRenderedImageFactory;Ljava/awt/image/renderable/ParameterBlock;)V",
            ),
            ("getSources", "()Ljava/util/Vector;"),
            ("getProperty", "(Ljava/lang/String;)Ljava/lang/Object;"),
            ("getPropertyNames", "()[Ljava/lang/String;"),
            ("isDynamic", "()Z"),
            ("getWidth", "()F"),
            ("getHeight", "()F"),
            ("getMinX", "()F"),
            ("getMinY", "()F"),
            (
                "setParameterBlock",
                "(Ljava/awt/image/renderable/ParameterBlock;)Ljava/awt/image/renderable/ParameterBlock;",
            ),
            (
                "getParameterBlock",
                "()Ljava/awt/image/renderable/ParameterBlock;",
            ),
            (
                "createScaledRendering",
                "(IILjava/awt/RenderingHints;)Ljava/awt/image/RenderedImage;",
            ),
            ("createDefaultRendering", "()Ljava/awt/image/RenderedImage;"),
            (
                "createRendering",
                "(Ljava/awt/image/renderable/RenderContext;)Ljava/awt/image/RenderedImage;",
            ),
        ],
        Producer => &[
            (
                "<init>",
                "(Ljava/awt/image/renderable/RenderableImage;Ljava/awt/image/renderable/RenderContext;)V",
            ),
            (
                "setRenderContext",
                "(Ljava/awt/image/renderable/RenderContext;)V",
            ),
            ("addConsumer", "(Ljava/awt/image/ImageConsumer;)V"),
            ("isConsumer", "(Ljava/awt/image/ImageConsumer;)Z"),
            ("removeConsumer", "(Ljava/awt/image/ImageConsumer;)V"),
            ("startProduction", "(Ljava/awt/image/ImageConsumer;)V"),
            (
                "requestTopDownLeftRightResend",
                "(Ljava/awt/image/ImageConsumer;)V",
            ),
            ("run", "()V"),
        ],
        Context => &[
            (
                "<init>",
                "(Ljava/awt/geom/AffineTransform;Ljava/awt/Shape;Ljava/awt/RenderingHints;)V",
            ),
            ("<init>", "(Ljava/awt/geom/AffineTransform;)V"),
            (
                "<init>",
                "(Ljava/awt/geom/AffineTransform;Ljava/awt/RenderingHints;)V",
            ),
            (
                "<init>",
                "(Ljava/awt/geom/AffineTransform;Ljava/awt/Shape;)V",
            ),
            ("getRenderingHints", "()Ljava/awt/RenderingHints;"),
            ("setRenderingHints", "(Ljava/awt/RenderingHints;)V"),
            ("setTransform", "(Ljava/awt/geom/AffineTransform;)V"),
            (
                "preConcatenateTransform",
                "(Ljava/awt/geom/AffineTransform;)V",
            ),
            (
                "preConcetenateTransform",
                "(Ljava/awt/geom/AffineTransform;)V",
            ),
            ("concatenateTransform", "(Ljava/awt/geom/AffineTransform;)V"),
            ("concetenateTransform", "(Ljava/awt/geom/AffineTransform;)V"),
            ("getTransform", "()Ljava/awt/geom/AffineTransform;"),
            ("setAreaOfInterest", "(Ljava/awt/Shape;)V"),
            ("getAreaOfInterest", "()Ljava/awt/Shape;"),
            ("clone", "()Ljava/lang/Object;"),
        ],
        Factory => &[(
            "create",
            "(Ljava/awt/image/renderable/ParameterBlock;Ljava/awt/RenderingHints;)Ljava/awt/image/RenderedImage;",
        )],
        ImageProducer => &[
            ("addConsumer", "(Ljava/awt/image/ImageConsumer;)V"),
            ("isConsumer", "(Ljava/awt/image/ImageConsumer;)Z"),
            ("removeConsumer", "(Ljava/awt/image/ImageConsumer;)V"),
            ("startProduction", "(Ljava/awt/image/ImageConsumer;)V"),
            (
                "requestTopDownLeftRightResend",
                "(Ljava/awt/image/ImageConsumer;)V",
            ),
        ],
        Consumer => &[
            ("setDimensions", "(II)V"),
            ("setProperties", "(Ljava/util/Hashtable;)V"),
            ("setColorModel", "(Ljava/awt/image/ColorModel;)V"),
            ("setHints", "(I)V"),
            ("setPixels", "(IIIILjava/awt/image/ColorModel;[BII)V"),
            ("setPixels", "(IIIILjava/awt/image/ColorModel;[III)V"),
            ("imageComplete", "(I)V"),
        ],
    }
}
