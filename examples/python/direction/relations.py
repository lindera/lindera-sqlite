"""The diagnostic of reversed relations in Japanese: the sentence patterns.

A group is two documents with the same words and the reversed relation, and
the queries that ask for one or the other. The idea is that of SwitchIR
(Wu and Zhang, arXiv:2611.15417), with a plain sentence as the query instead
of an instruction. The six relations are the six of that paper.

Each pattern gives four templates over an item's fields. `{a}` and `{b}` are
the two entities; the reversed direction is the same template with the two
exchanged.

- `query`: the query, as a sentence without a period.
- `query_equivalent`: the same meaning in another word order.
- `document`: the document that states the relation, with some context.
- `document_paraphrase`: a document that states the same relation in another
  construction (a passive, a converse verb, an antonym).

Entities are nouns that IPADIC keeps as one word, and both directions have to
be plausible: `build.py` checks the first.
"""

PATTERNS = [
    {
        "relation": "action",
        "name": "action",
        "query": "{a}が{b}を{v}",
        "query_equivalent": "{b}を{a}が{v}",
        "document": "{context}{a}が{b}を{v}。",
        "document_paraphrase": "{context}{b}が{a}に{v2}。",
        "fields": ("a", "b", "v", "v2", "context"),
        "items": [
            ("犬", "猫", "追いかけた", "追いかけられた", "昨日、公園で"),
            ("犬", "人", "噛んだ", "噛まれた", "先週、駅前で"),
            ("兄", "弟", "叩いた", "叩かれた", "今朝、玄関で"),
            ("先生", "生徒", "褒めた", "褒められた", "放課後、教室で"),
            ("警官", "記者", "呼び止めた", "呼び止められた", "昨夜、交差点で"),
            ("母", "娘", "起こした", "起こされた", "今朝、六時に"),
            ("医師", "弁護士", "訴えた", "訴えられた", "去年、東京で"),
            ("社長", "部長", "説得した", "説得された", "会議の前に、"),
            ("監督", "選手", "批判した", "批判された", "試合の後、"),
            ("姉", "妹", "励ました", "励まされた", "試験の前に、"),
            ("客", "店員", "呼んだ", "呼ばれた", "昼過ぎ、売り場で"),
            ("父", "息子", "叱った", "叱られた", "夕食の後、"),
            ("祖母", "孫", "抱きしめた", "抱きしめられた", "空港の出口で"),
            ("議員", "知事", "支持した", "支持された", "選挙の前に、"),
            ("夫", "妻", "見送った", "見送られた", "今朝、駅で"),
            ("上司", "部下", "疑った", "疑われた", "調査の間、"),
            ("猫", "鳥", "見つめた", "見つめられた", "庭の隅で"),
        ],
    },
    {
        "relation": "transfer",
        "name": "transfer",
        "query": "{a}が{b}に{n}を{v}",
        "query_equivalent": "{b}に{a}が{n}を{v}",
        "document": "{context}{a}が{b}に{n}を{v}。",
        "document_paraphrase": "{context}{b}が{a}から{n}を{v2}。",
        "fields": ("a", "b", "n", "v", "v2", "context"),
        "items": [
            ("佐藤", "鈴木", "資料", "送った", "受け取った", "昨日、"),
            ("田中", "山本", "本", "貸した", "借りた", "先週、"),
            ("姉", "妹", "手紙", "送った", "受け取った", "先月、"),
            ("兄", "弟", "金", "貸した", "借りた", "去年、"),
            ("部長", "課長", "結果", "伝えた", "聞いた", "会議の後、"),
            ("父", "母", "鍵", "渡した", "受け取った", "今朝、"),
            ("井上", "木村", "英語", "教えた", "教わった", "夏休みに、"),
            ("高橋", "伊藤", "車", "売った", "買った", "三月に、"),
            ("渡辺", "中村", "土地", "売った", "買った", "十年前に、"),
            ("小林", "加藤", "写真", "送った", "受け取った", "旅行の後、"),
            ("祖父", "孫", "時計", "贈った", "贈られた", "誕生日に、"),
            ("店長", "店員", "鍵", "預けた", "預かった", "閉店の後、"),
            ("社長", "秘書", "書類", "渡した", "受け取った", "出張の前に、"),
            ("吉田", "山田", "傘", "貸した", "借りた", "雨の日に、"),
            ("友人", "同僚", "仕事", "紹介した", "紹介された", "春に、"),
            ("妻", "夫", "荷物", "送った", "受け取った", "月曜に、"),
            ("記者", "議員", "情報", "伝えた", "聞いた", "選挙の前に、"),
        ],
    },
    {
        "relation": "cause",
        "name": "cause-hikiokosu",
        "query": "{a}が{b}を引き起こした",
        "query_equivalent": "{b}を{a}が引き起こした",
        "document": "{context}{a}が{b}を引き起こした。",
        "document_paraphrase": "{context}{b}は{a}によって引き起こされた。",
        "fields": ("a", "b", "context"),
        "items": [
            ("不眠", "ストレス", "この調査では、"),
            ("渋滞", "事故", "その日の朝、"),
            ("不況", "失業", "その国では、"),
            ("停電", "火災", "その夜、"),
            ("残業", "ミス", "現場では、"),
            ("貧困", "犯罪", "その地域では、"),
        ],
    },
    {
        "relation": "cause",
        "name": "cause-maneku",
        "query": "{a}が{b}を招いた",
        "query_equivalent": "{b}を{a}が招いた",
        "document": "{context}{a}が{b}を招いた。",
        "document_paraphrase": "{context}{b}の原因は{a}だった。",
        "fields": ("a", "b", "context"),
        "items": [
            ("不安", "不眠", "患者の多くで、"),
            ("値上げ", "赤字", "その店では、"),
            ("混乱", "デマ", "災害の直後、"),
            ("対立", "不信", "両国の間で、"),
            ("孤独", "病気", "高齢者の間で、"),
            ("借金", "離婚", "その家庭では、"),
        ],
    },
    {
        "relation": "cause",
        "name": "cause-motarasu",
        "query": "{a}が{b}をもたらした",
        "query_equivalent": "{b}を{a}がもたらした",
        "document": "{context}{a}が{b}をもたらした。",
        "document_paraphrase": "{context}{b}は{a}によってもたらされた。",
        "fields": ("a", "b", "context"),
        "items": [
            ("増税", "不況", "この十年で、"),
            ("成長", "投資", "その国では、"),
            ("競争", "値下げ", "市場では、"),
            ("対立", "改革", "党内では、"),
            ("自信", "成功", "その年、"),
        ],
    },
    {
        "relation": "order",
        "name": "order-ato",
        "query": "{a}の後に{b}をした",
        "query_equivalent": "{b}は{a}の後にした",
        "document": "{context}{a}の後に{b}をした。",
        "document_paraphrase": "{context}{b}の前に{a}をした。",
        "fields": ("a", "b", "context"),
        "items": [
            ("会議", "食事", "昨日は、"),
            ("掃除", "洗濯", "休みの日に、"),
            ("練習", "休憩", "午後は、"),
            ("散歩", "買い物", "今朝は、"),
            ("勉強", "運動", "放課後は、"),
            ("説明", "質問", "授業では、"),
            ("仕事", "食事", "金曜は、"),
            ("読書", "昼寝", "日曜は、"),
            ("料理", "掃除", "週末は、"),
        ],
    },
    {
        "relation": "order",
        "name": "order-tsugi",
        "query": "{a}の次に{b}を行った",
        "query_equivalent": "{b}を{a}の次に行った",
        "document": "{context}{a}の次に{b}を行った。",
        "document_paraphrase": "{context}{b}の前に{a}を行った。",
        "fields": ("a", "b", "context"),
        "items": [
            ("検査", "手術", "その病院では、"),
            ("点検", "清掃", "工場では、"),
            ("審査", "発表", "大会では、"),
            ("調査", "契約", "担当者は、"),
            ("研修", "面接", "人事部は、"),
            ("投票", "討論", "議会は、"),
            ("実験", "計算", "研究室では、"),
            ("測量", "工事", "現場では、"),
        ],
    },
    {
        "relation": "comparison",
        "name": "comparison",
        "query": "{a}は{b}より{v}",
        "query_equivalent": "{b}より{a}のほうが{v}",
        "document": "{context}{a}は{b}より{v}。",
        "document_paraphrase": "{context}{b}は{a}より{v2}。",
        "fields": ("a", "b", "v", "v2", "context"),
        "items": [
            ("電車", "バス", "速い", "遅い", "この区間では、"),
            ("机", "椅子", "重い", "軽い", "この部屋では、"),
            ("紅茶", "コーヒー", "安い", "高い", "この店では、"),
            ("英語", "数学", "難しい", "易しい", "この学校では、"),
            ("肉", "魚", "高い", "安い", "この市場では、"),
            ("犬", "猫", "大きい", "小さい", "この家では、"),
            ("兄", "弟", "強い", "弱い", "将棋では、"),
            ("駅", "空港", "新しい", "古い", "この町では、"),
            ("川", "湖", "深い", "浅い", "この地方では、"),
            ("春", "秋", "長い", "短い", "この国では、"),
            ("米", "麦", "高い", "安い", "今年は、"),
            ("佐藤", "鈴木", "速い", "遅い", "百メートル走では、"),
            ("田中", "山本", "強い", "弱い", "卓球では、"),
            ("北", "南", "寒い", "暖かい", "この島では、"),
            ("朝", "夜", "寒い", "暖かい", "この季節は、"),
            ("鉄道", "道路", "古い", "新しい", "この県では、"),
            ("父", "母", "厳しい", "優しい", "我が家では、"),
        ],
    },
    {
        "relation": "hierarchy",
        "name": "hierarchy-baishu",
        "query": "{a}が{b}を買収した",
        "query_equivalent": "{b}を{a}が買収した",
        "document": "{context}{a}が{b}を買収した。",
        "document_paraphrase": "{context}{b}は{a}に買収された。",
        "fields": ("a", "b", "context"),
        "items": [
            ("銀行", "商社", "去年、"),
            ("メーカー", "問屋", "この春、"),
            ("ホテル", "劇場", "三年前に、"),
            ("スーパー", "コンビニ", "その町では、"),
            ("鉄道", "百貨店", "戦後、"),
        ],
    },
    {
        "relation": "hierarchy",
        "name": "hierarchy-joshi",
        "query": "{a}は{b}の上司だ",
        "query_equivalent": "{b}の上司は{a}だ",
        "document": "{context}{a}は{b}の上司だ。",
        "document_paraphrase": "{context}{b}は{a}の部下だ。",
        "fields": ("a", "b", "context"),
        "items": [
            ("田中", "山本", "営業部では、"),
            ("佐藤", "鈴木", "この工場では、"),
            ("高橋", "伊藤", "経理課では、"),
            ("渡辺", "中村", "新しい支店では、"),
        ],
    },
    {
        "relation": "hierarchy",
        "name": "hierarchy-kantoku",
        "query": "{a}が{b}を監督する",
        "query_equivalent": "{b}を{a}が監督する",
        "document": "{context}{a}が{b}を監督する。",
        "document_paraphrase": "{context}{b}は{a}に監督される。",
        "fields": ("a", "b", "context"),
        "items": [
            ("議会", "政府", "この事業では、"),
            ("財団", "学会", "この計画では、"),
            ("組合", "連合", "この活動では、"),
            ("協会", "連盟", "この大会では、"),
        ],
    },
    {
        "relation": "hierarchy",
        "name": "hierarchy-senpai",
        "query": "{a}は{b}の先輩だ",
        "query_equivalent": "{b}の先輩は{a}だ",
        "document": "{context}{a}は{b}の先輩だ。",
        "document_paraphrase": "{context}{b}は{a}の後輩だ。",
        "fields": ("a", "b", "context"),
        "items": [
            ("小林", "加藤", "大学では、"),
            ("吉田", "山田", "野球部では、"),
            ("松本", "井上", "この職場では、"),
            ("木村", "清水", "高校では、"),
        ],
    },
]

RELATION_LABELS = {
    "action": "動作の主体と対象",
    "transfer": "受け渡し",
    "cause": "因果",
    "order": "時間の順",
    "comparison": "大小の比較",
    "hierarchy": "上下の関係",
}

# The second set of patterns (other constructions), in its own file.
from patterns_more import MORE_PATTERNS  # noqa: E402

PATTERNS.extend(MORE_PATTERNS)
