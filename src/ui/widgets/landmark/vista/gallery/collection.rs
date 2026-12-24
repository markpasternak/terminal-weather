//! Every painting of the Gallery view, with the weather it goes with.

use super::paintings::{Mood, Painting};

/// Lists paintings: the file in `assets/gallery` and whose it is, when it is shown
/// and how dark it is. Then, if there are any, its water and its skyline.
macro_rules! paintings {
    ($(
        $file:literal $credit:literal
        $($mood:ident)+, dark $darkness:literal
        $(, water $top:literal $bottom:literal)?
        $(, sky $($height:literal)+)?;
    )+) => {
        &[$(Painting {
            credit: $credit,
            file: include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/gallery/",
                $file,
                ".jpg"
            )),
            moods: &[$(Mood::$mood),+],
            darkness: $darkness,
            water: paintings!(@water $($top $bottom)?),
            skyline: &[$($($height),+)?],
        }),+]
    };
    (@water) => { None };
    (@water $top:literal $bottom:literal) => { Some(($top, $bottom)) };
}

pub(super) static PAINTINGS: &[Painting] = paintings! {
    "clear-sky" "Hokusai, South Wind, Clear Sky, ca. 1830–32"
        ClearDay, dark 0.0,
        sky 0.95 0.89 0.83 0.75 0.62 0.48 0.26 0.0 0.0 0.22 0.45;
    "pourville" "Claude Monet, Low Tide at Pourville, 1882"
        ClearDay, dark 0.0, water 0.7 1.0,
        sky 0.66 0.66 0.66 0.64 0.55 0.38 0.35 0.35 0.36 0.38 0.4;
    "little-pond" "Childe Hassam, The Little Pond, Appledore, 1890"
        ClearDay, dark 0.0, water 0.8 1.0,
        sky 0.65 0.62 0.6 0.62 0.64 0.64 0.62 0.6 0.58 0.58 0.56;
    "marseille" "Paul Cezanne, The Bay of Marseille, ca. 1885"
        ClearDay, dark 0.0, water 0.42 0.58,
        sky 0.2 0.2 0.25 0.25 0.18 0.14 0.15 0.17 0.1 0.12 0.15;
    "reapers" "John Singer Sargent, Reapers Resting in a Wheat Field, 1885"
        ClearDay, dark 0.0;
    "rance" "Pierre Henri de Valenciennes, The Banks of the Rance, ca. 1785"
        ClearDay, dark 0.2, water 0.76 1.0,
        sky 0.35 0.35 0.35 0.4 0.42 0.5 0.58 0.68 0.7 0.7 0.68;
    "nile" "Eugène Fromentin, On the Nile, 1871"
        ClearDay, dark 0.2;
    "cabasson" "Henri-Edmond Cross, Beach at Cabasson, 1891–92"
        ClearDay, dark 0.0, water 0.17 0.36;
    "andelys" "Paul Signac, Les Andelys, Côte d'Aval, 1886"
        ClearDay, dark 0.0, water 0.64 0.76,
        sky 0.2 0.1 0.1 0.1 0.1 0.12 0.12 0.13 0.02 0.18 0.2;
    "lake-misaka" "Hokusai, Reflection in the Lake at Misaka, ca. 1830–32"
        ClearDay, dark 0.0, water 0.8 1.0;
    "grand-canal" "Canaletto, The Grand Canal Looking Southeast, 1730s"
        ClearDay, dark 0.0, water 0.86 1.0,
        sky 0.3 0.33 0.2 0.5 0.55 0.55 0.58 0.5 0.0 0.3 0.1;

    "cloud-study" "John Constable, Cloud Study, 1830–35"
        BrokenClouds, dark 0.0,
        sky 0.92;
    "watering-place" "Alfred Sisley, Watering Place at Marly, 1875"
        BrokenClouds, dark 0.0, water 0.8 0.9,
        sky 0.36 0.36 0.42 0.5 0.55 0.58 0.58 0.55 0.42 0.42 0.55;
    "wheat-field" "Vincent van Gogh, Wheat Field with Cypresses, 1889"
        BrokenClouds, dark 0.0,
        sky 0.68 0.7 0.68 0.68 0.65 0.58 0.55 0.5 0.0 0.0 0.3;
    "venice" "J. M. W. Turner, Venice, from the Porch of the Salute, ca. 1835"
        BrokenClouds, dark 0.0, water 0.78 1.0,
        sky 0.2 0.28 0.2 0.28 0.2 0.5 0.5 0.5 0.42 0.2 0.05;
    "alps" "Gustave Courbet, Panoramic View of the Alps, 1877"
        BrokenClouds, dark 0.2,
        sky 0.48 0.46 0.36 0.32 0.25 0.2 0.2 0.22 0.26 0.3 0.28;
    "field-road" "Jacob van Ruisdael, Wheat Fields, ca. 1670"
        BrokenClouds, dark 0.2,
        sky 0.75 0.75 0.74 0.72 0.55 0.5 0.55 0.56 0.35 0.33 0.5;
    "vicovaro" "Simon Denis, Mountainous Landscape at Vicovaro, ca. 1786–97"
        BrokenClouds, dark 0.1,
        sky 0.76 0.73 0.74 0.65 0.61 0.66 0.7 0.7 0.72 0.74 0.74;
    "northern-cuba" "Charles DeWolf Brownell, Sky, Northern Cuba, ca. 1853–66"
        BrokenClouds, dark 0.0,
        sky 0.78 0.72 0.6 0.72 0.72 0.42 0.75 0.78 0.78 0.74 0.75;
    "pirna" "Bernardo Bellotto, View of Pirna, ca. 1760"
        BrokenClouds, dark 0.1,
        sky 0.3 0.4 0.5 0.5 0.46 0.42 0.4 0.5 0.5 0.42 0.42;
    "cliff-walk" "Claude Monet, Cliff Walk at Pourville, 1882"
        BrokenClouds, dark 0.0, water 0.27 0.4,
        sky 0.24 0.24 0.24 0.24 0.24 0.24 0.2 0.2 0.22 0.05 0.0;

    "storm" "George Inness, The Storm, 1876"
        Overcast, dark 0.1,
        sky 0.74 0.75 0.75 0.76 0.74 0.64 0.64 0.64 0.7 0.74 0.75;
    "breaking-storm" "Winslow Homer, Breaking Storm, Coast of Maine, 1894"
        Overcast, dark 0.0, water 0.69 0.95,
        sky 0.67;
    "sainte-adresse" "Claude Monet, The Beach at Sainte-Adresse, 1867"
        Overcast, dark 0.1, water 0.6 0.7,
        sky 0.3 0.42 0.44 0.5 0.54 0.52 0.5 0.52 0.58 0.58 0.58;
    "marne-in-winter" "Camille Pissarro, The Banks of the Marne in Winter, 1866"
        Overcast, dark 0.4,
        sky 0.23 0.22 0.22 0.25 0.28 0.33 0.37 0.42 0.46 0.5 0.55;
    "approaching-storm" "Eugène Boudin, Approaching Storm, 1864"
        Overcast, dark 0.3,
        sky 0.12 0.1 0.0 0.1 0.4 0.3 0.28 0.3 0.2 0.16 0.4;
    "windmill" "Jacob van Ruisdael, Landscape with a Windmill, 1646"
        Overcast, dark 0.4,
        sky 0.6 0.6 0.6 0.58 0.42 0.2 0.18 0.0 0.0 0.25 0.28;
    "villerville" "Charles François Daubigny, Villerville Seen from Le Ratier, 1855"
        Overcast, dark 0.1,
        sky 0.66 0.66 0.66 0.66 0.66 0.66 0.6 0.58 0.58 0.58 0.6;
    "plowed-field" "Georges Michel, Landscape with a Plowed Field, after 1827"
        Overcast, dark 0.4,
        sky 0.6 0.6 0.6 0.6 0.6 0.6 0.6 0.54 0.56 0.6 0.62;
    "fishing-boats" "Jan van Goyen, Fishing Boats off an Estuary, 1633"
        Overcast, dark 0.2, water 0.82 1.0,
        sky 0.65 0.65 0.6 0.7 0.78 0.78 0.56 0.3 0.2 0.6 0.75;
    "wheelbarrow" "Vincent van Gogh, Landscape with Wheelbarrow, 1883"
        Overcast, dark 0.1,
        sky 0.42;
    "feige-waterfall" "Johan Christian Dahl, Feige Waterfall, 1848"
        Overcast, dark 0.4,
        sky 0.0 0.0 0.0 0.1 0.25 0.38 0.35 0.2 0.05 0.0 0.0;
    "grey-and-silver" "James McNeill Whistler, Grey and Silver: Old Battersea Reach, 1863"
        Overcast, dark 0.1;
    "branch-hill-pond" "John Constable, Branch Hill Pond, Hampstead, 1828"
        Overcast, dark 0.3,
        sky 0.5 0.44 0.55 0.55 0.55 0.55 0.52 0.42 0.4 0.44 0.48;

    "sunshower" "Hiroshige, Sunshower at Nihonbashi, 1833–34"
        RainyDay, dark 0.0;
    "april-shower" "William Turner of Oxford, An April Shower, 1842"
        RainyDay, dark 0.0, water 0.8 1.0;
    "night-rain" "Hiroshige, Night Rain at Karasaki, ca. 1835"
        RainyDay RainyNight, dark 0.3, water 0.76 1.0;
    "paris-street" "Gustave Caillebotte, Paris Street; Rainy Day, 1877"
        RainyDay, dark 0.1;
    "shono" "Hiroshige, Sudden Shower at Shōno, 1834–35"
        RainyDay, dark 0.2;
    "kutsukake" "Keisai Eisen, Rain near Kutsukake Station, ca. 1835"
        RainyDay, dark 0.1;
    "journey-home" "David Cox, Journey Home, 1833"
        RainyDay, dark 0.1,
        sky 0.66;
    "after-a-shower" "George Inness, After a Summer Shower, 1894"
        RainyDay, dark 0.0;
    "newburyport" "Martin Johnson Heade, Newburyport Meadows, ca. 1876–81"
        RainyDay, dark 0.2,
        sky 0.55 0.58 0.64 0.64 0.66 0.66 0.66 0.64 0.62 0.6 0.6;

    "thunder-storm" "Martin Johnson Heade, Approaching Thunder Storm, 1859"
        Thunder, dark 0.6, water 0.72 0.9,
        sky 0.56 0.56 0.55 0.55 0.55 0.55 0.54 0.54 0.54 0.53 0.53;
    "storm-below-fuji" "Hokusai, Storm below Mount Fuji, ca. 1830–32"
        Thunder, dark 0.1;
    "storm-clouds" "Albert Bierstadt, Fir Trees and Storm Clouds, ca. 1870"
        Thunder, dark 0.8,
        sky 0.7 0.66 0.58 0.66 0.68 0.66 0.66 0.7 0.68 0.7 0.55;
    "waterspout" "Gustave Courbet, The Waterspout, 1870"
        Thunder, dark 0.5,
        sky 0.6 0.6 0.6 0.6 0.58 0.5 0.45 0.25 0.05 0.0 0.0;
    "northeaster" "Winslow Homer, Northeaster, 1895"
        Thunder, dark 0.2, water 0.3 0.68;
    "lake-of-thun" "J. M. W. Turner, Lake of Thun, 1808"
        Thunder, dark 0.3;
    "storm-behind-wight" "Julius Caesar Ibbetson, A Storm behind the Isle of Wight, 1790s"
        Thunder, dark 0.6;

    "morning-mist" "Hiroshige, Mishima: Morning Mist, ca. 1833–34"
        Fog, dark 0.0;
    "waterloo-bridge" "Claude Monet, Waterloo Bridge, Gray Weather, 1900"
        Fog, dark 0.3, water 0.78 1.0;
    "miyanokoshi" "Hiroshige, Miyanokoshi, ca. 1835–38"
        Fog, dark 0.3;
    "misty-hills" "Zha Shibiao, Landscape after Mi Fei, 1684"
        Fog, dark 0.0;
    "sea-morning" "Joseph Vernet, Morning, 1760"
        Fog, dark 0.3;
    "loch-katrine" "John Glover, Early Morning near Loch Katrine, before 1831"
        Fog, dark 0.0;
    "in-the-mist" "Utagawa Kunisada, Landscape in the Mist, mid-19th century"
        Fog, dark 0.0;
    "lake-george" "John Frederick Kensett, Lake George, 1869"
        Fog, dark 0.2, water 0.72 1.0,
        sky 0.35 0.45 0.55 0.55 0.4 0.35 0.28 0.18 0.3 0.3 0.22;

    "snowy-evening" "Hiroshige, A Snowy Evening at Kanbara, ca. 1833–34"
        SnowyDay SnowyNight, dark 0.4;
    "melting-snow" "Frits Thaulow, Melting Snow, 1887"
        SnowyDay SnowyNight, dark 0.1, water 0.85 1.0;
    "stack-in-snow" "Claude Monet, Stack of Wheat, Snow Effect, 1890–91"
        SnowyDay, dark 0.1;
    "love-of-winter" "George Bellows, Love of Winter, 1914"
        SnowyDay, dark 0.4;
    "ice-bound-falls" "Ernest Lawson, Ice-Bound Falls, 1919"
        SnowyDay, dark 0.0;
    "red-school-house" "George Henry Durrie, Red School House, 1858"
        SnowyDay, dark 0.2;
    "niagara-in-winter" "Jasper Francis Cropsey, Niagara Falls in Winter, 1868"
        SnowyDay, dark 0.0, water 0.82 0.92,
        sky 0.3 0.3 0.35 0.38 0.38 0.37 0.37 0.33 0.28 0.3 0.2;
    "boat-bridge" "Hokusai, The Boat Bridge at Sano, early 1830s"
        SnowyDay, dark 0.1;
    "kiso-mountains" "Hiroshige, The Kiso Mountains in Snow, 1857"
        SnowyDay, dark 0.0;

    "twilight" "Frederic Edwin Church, Twilight in the Wilderness, 1860"
        LowSun, dark 0.8,
        sky 0.5 0.6 0.65 0.7 0.72 0.73 0.74 0.61 0.0 0.0 0.0;
    "sunset-sky" "John Frederick Kensett, Sunset Sky, 1872"
        LowSun, dark 0.3, water 0.77 1.0,
        sky 0.5;
    "mist-at-sunset" "Sanford Robinson Gifford, Mist Rising at Sunset, ca. 1861"
        LowSun, dark 0.6,
        sky 0.5 0.52 0.53 0.59 0.56 0.57 0.57 0.55 0.53 0.52 0.5;
    "hallingdal" "Johan Christian Dahl, View over Hallingdal, 1844"
        LowSun, dark 0.7,
        sky 0.12 0.14 0.18 0.2 0.22 0.18 0.16 0.16 0.14 0.14 0.1;
    "red-sunset" "Arkhyp Kuindzhi, Red Sunset, 1905–8"
        LowSun, dark 0.7, water 0.82 0.92;
    "isola-bella" "Sanford Robinson Gifford, Isola Bella in Lago Maggiore, 1871"
        LowSun, dark 0.5, water 0.75 1.0;
    "stage-fort" "Fitz Henry Lane, Stage Fort across Gloucester Harbor, 1862"
        LowSun, dark 0.3, water 0.75 0.9,
        sky 0.55 0.55 0.5 0.5 0.62 0.6 0.6 0.6 0.6 0.6 0.6;
    "arreso" "Johan Thomas Lundbye, An Evening beside Lake Arresø, ca. 1837"
        LowSun, dark 0.2,
        sky 0.46 0.4 0.28 0.4 0.46 0.46 0.46 0.46 0.46 0.46 0.46;
    "isawa" "Hokusai, Dawn at Isawa in Kai Province, ca. 1830–32"
        LowSun, dark 0.2;
    "winter-sky" "George Inness, A Winter Sky, 1866"
        LowSun, dark 0.7;
    "moulins" "Henri-Joseph Harpignies, A View of Moulins, ca. 1850–60"
        LowSun, dark 0.3,
        sky 0.68 0.68 0.65 0.6 0.45 0.45 0.5 0.5 0.32 0.5 0.66;

    "seba" "Hiroshige, Seba, ca. 1835–38"
        ClearNight, dark 0.55, water 0.86 1.0;
    "moonlight" "Joseph Vernet, Moonlight, 18th century"
        ClearNight CloudyNight, dark 1.0, water 0.78 1.0;
    "chikugo" "Hiroshi Yoshida, Evening on the Chikugo River, 1927"
        ClearNight, dark 0.9, water 0.85 1.0;
    "two-men" "Caspar David Friedrich, Two Men Contemplating the Moon, ca. 1825–30"
        ClearNight, dark 0.8;
    "kanazawa" "Hiroshige, Eight Views of Kanazawa at Night, 1857"
        ClearNight, dark 0.5;
    "ship-by-moonlight" "Ivan Aivazovsky, Ship by Moonlight"
        ClearNight, dark 0.8, water 0.65 1.0;
    "landscape-with-stars" "Henri-Edmond Cross, Landscape with Stars, ca. 1905–8"
        ClearNight, dark 0.5;
    "ishiyama" "Hiroshige, The Autumn Moon at Ishiyama, ca. 1835"
        ClearNight, dark 0.4;

    "copenhagen" "Johan Christian Dahl, Copenhagen Harbor by Moonlight, 1846"
        CloudyNight, dark 1.0, water 0.74 0.9;
    "north-cape" "Peder Balke, The North Cape by Moonlight, 1848"
        CloudyNight, dark 1.0, water 0.8 1.0,
        sky 0.7 0.7 0.7 0.5 0.5 0.5 0.5 0.5 0.5 0.5 0.5;
    "wood-island" "Winslow Homer, Moonlight, Wood Island Light, 1894"
        CloudyNight, dark 1.0, water 0.22 0.72;
    "mother-and-child" "Johan Christian Dahl, Mother and Child by the Sea, 1830"
        CloudyNight, dark 1.0, water 0.64 0.74;
    "virgils-tomb" "Joseph Wright of Derby, Virgil's Tomb by Moonlight, 1779"
        CloudyNight, dark 0.9;
    "through-the-clouds" "Kobayashi Kiyochika, Moonlight through the Clouds, 1929"
        CloudyNight, dark 0.5, water 0.9 1.0;

    "azuma" "Hiroshige, Night Rain at the Azuma Shrine, mid-1830s"
        RainyNight, dark 0.7;
    "oyama" "Toyokuni II, Night Rain at Ōyama, ca. 1830"
        RainyNight, dark 0.5;
    "ochanomizu" "Utagawa Kuniyoshi, Ochanomizu in the Rain, mid-19th century"
        RainyNight, dark 0.6;
    "koizumi" "Hiroshige, Evening Rain at Koizumi, ca. 1835"
        RainyNight, dark 0.3;

    "reconnaissance" "Frederic Remington, A Reconnaissance, 1902"
        SnowyNight, dark 0.8;
    "frozen-river" "Aert van der Neer, Sports on a Frozen River, ca. 1660"
        SnowyNight, dark 0.6,
        sky 0.3 0.4 0.42 0.42 0.42 0.46 0.48 0.5 0.48 0.46 0.44;
    "winter-landscape" "Keisai Eisen, Winter Landscape"
        SnowyNight, dark 0.3;
    "winter-moonlight" "Henry Farrer, Winter Scene in Moonlight, 1869"
        SnowyNight, dark 0.4,
        sky 0.42 0.42 0.6 0.65 0.6 0.5 0.45 0.5 0.6 0.7 0.7;
};
